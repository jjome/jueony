#requires -Version 7.0
<#
.SYNOPSIS
R15 integrated regression: wrapper-only tests, the packaged editor's real path and Hangul comparison
results are recorded against one engine fingerprint and keyed by document SHA-256.

.DESCRIPTION
Layers
  wrapper  Selected cargo-test targets of engine/rhwp-wrap and, when a GNU toolchain and a corpus are
           available, the wrapper-only probe scripts/native-verification/r15_corpus_roundtrip.rs.
  app      Selected cargo-test targets of apps/editor-native and the verified package's jueony-doc.exe
           on every corpus document: normal results and expected failures.
  package  Script targets are listed with their commands. This runner does not execute them.
  hancom   Hangul 2024 comparison results are read, checked against the same fingerprint and package
           manifest, and reported in a separate section. They never change the automated status.

The runner writes <OutputDirectory>/integrated-regression.json and integrated-regression.md, then throws
when the automated status is AUTOMATED_FAIL.
#>
[CmdletBinding()]
param(
    [string]$FingerprintPath,
    [string]$EngineDirectory,
    [string]$ImpactPath,
    [switch]$Full,
    [string]$PackageDirectory,
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [string]$CorpusDirectory,
    [string]$BundleDirectory,
    [string]$HancomN041Result,
    [string]$HancomN042Result,
    [string]$MingwBinDirectory,
    [string]$CargoTargetDirectory,
    [string]$RustToolchainDirectory,
    [string]$WrapperRlib,
    [string]$PdfInfo,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string[]]$AllowedConvertRefusal = @(),
    [switch]$SkipCargo,
    [switch]$SkipWrapperProbe,
    [ValidateRange(5, 3600)][int]$TimeoutSeconds = 60,
    [ValidateRange(60, 86400)][int]$CargoTimeoutSeconds = 7200,
    [ValidateRange(1, 256)][int]$Jobs = 4,
    [string]$MapPath,
    [string]$RepositoryRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The integrated regression requires Windows and PowerShell 7.' }
if ([bool]$ImpactPath -eq [bool]$Full) { throw 'Specify exactly one of -ImpactPath and -Full.' }
if ($CorpusDirectory -and $BundleDirectory) { throw 'Specify at most one of -CorpusDirectory and -BundleDirectory.' }
if ([bool]$PackageDirectory -ne [bool]$ExpectedManifestSha256) {
    throw 'Specify both the package directory and its trusted manifest SHA-256.'
}
if (!$FingerprintPath -and !$EngineDirectory -and !$PackageDirectory) {
    throw 'Specify -FingerprintPath, or a prepared engine directory and/or a package to compute the fingerprint.'
}
if (!$RepositoryRoot) { $RepositoryRoot = Split-Path -Parent $PSScriptRoot }
$repo = (Resolve-Path -LiteralPath $RepositoryRoot).ProviderPath
if (!$MapPath) { $MapPath = Join-Path $PSScriptRoot 'native-verification/change-impact-map.json' }
$outputPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
if (Test-Path -LiteralPath $outputPath) { throw 'Choose a new output directory.' }
foreach ($optional in $HancomN041Result, $HancomN042Result, $ImpactPath, $FingerprintPath, $PdfInfo, $WrapperRlib) {
    if ($optional -and !(Test-Path -LiteralPath $optional -PathType Leaf)) { throw "Input file not found: $optional" }
}

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-EngineFingerprintId($Engine) {
    $text = '{0}{4}{1}{4}{2}{4}{3}' -f $Engine['commit'], $Engine['sourceId'], $Engine['patchCount'],
        $Engine['sourceManifestSha256'], "`n"
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($text)
    return [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
}

function Read-JsonFile([string]$Path) {
    $text = [Text.UTF8Encoding]::new($false, $true).GetString([IO.File]::ReadAllBytes($Path)).TrimStart([char]0xfeff)
    return ($text | ConvertFrom-Json -AsHashtable -Depth 16)
}

function ConvertFrom-JsonText([string]$Text) {
    if (!$Text -or !$Text.Trim()) { return $null }
    try { return ($Text | ConvertFrom-Json -AsHashtable -Depth 16) } catch { return $null }
}

function Invoke-Tool([string]$Program, [string[]]$Arguments, [string]$WorkingDirectory, [int]$Seconds, [bool]$Restricted) {
    $start = [Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $start.WorkingDirectory = $WorkingDirectory
    if ($Restricted) {
        $start.Environment['PATH'] = "$(Join-Path $env:SystemRoot 'System32');$env:SystemRoot"
        $start.Environment['LC_ALL'] = 'C'
        foreach ($name in @($start.Environment.Keys | Where-Object { $_ -like 'JUEONY_*' })) {
            $null = $start.Environment.Remove($name)
        }
    }
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $output = $process.StandardOutput.ReadToEndAsync()
        $errors = $process.StandardError.ReadToEndAsync()
        $timedOut = !$process.WaitForExit(1000 * $Seconds)
        if ($timedOut) {
            try { $process.Kill($true) } catch [InvalidOperationException] { if (!$process.HasExited) { throw } }
            $null = $process.WaitForExit(5000)
        }
        $exitCode = -1
        if (!$timedOut) { $exitCode = $process.ExitCode }
        return [pscustomobject]@{
            ExitCode = $exitCode
            TimedOut = $timedOut
            Output = $output.GetAwaiter().GetResult()
            ErrorText = $errors.GetAwaiter().GetResult()
        }
    } finally { $process.Dispose() }
}

function Get-Diagnostic($Run) {
    if ($Run.TimedOut) { return 'TIMEOUT' }
    $line = @(($Run.ErrorText -split "`r?`n") | Where-Object { $_.Trim() } | Select-Object -Last 1)
    if ($line.Count) { return $line[0].Trim() }
    return $null
}

# ---------------------------------------------------------------------------------------------------------
# Inputs that must agree before anything runs.
# ---------------------------------------------------------------------------------------------------------
$map = Read-JsonFile $MapPath
if ($map['schema'] -ne 1 -or $map['targets'] -isnot [Collections.IDictionary]) { throw 'Invalid change-impact map.' }

$package = $null
$packageManifest = $null
if ($PackageDirectory) {
    $package = & (Join-Path $PSScriptRoot 'Package-NativeEditor.ps1') -VerifyDirectory $PackageDirectory `
        -ExpectedManifestSha256 $ExpectedManifestSha256
    $packageManifest = Read-JsonFile (Join-Path $package.Directory 'package.json')
}

if ($FingerprintPath) {
    $fingerprint = Read-JsonFile $FingerprintPath
    if ($fingerprint['schema'] -ne 1 -or $fingerprint['engine'] -isnot [Collections.IDictionary] -or
        (Get-EngineFingerprintId $fingerprint['engine']) -cne $fingerprint['engineFingerprintId']) {
        throw 'The fingerprint file is invalid or its ID does not match its engine fields.'
    }
} else {
    $options = @{ RepositoryRoot = $repo }
    if ($EngineDirectory) { $options.EngineDirectory = $EngineDirectory }
    if ($PackageDirectory) {
        $options.PackageDirectory = $PackageDirectory
        $options.ExpectedManifestSha256 = $ExpectedManifestSha256
    }
    $computed = & (Join-Path $PSScriptRoot 'Get-NativeEngineFingerprint.ps1') @options
    $fingerprint = ($computed | ConvertTo-Json -Depth 8 | ConvertFrom-Json -AsHashtable -Depth 8)
}
$fingerprintId = [string]$fingerprint['engineFingerprintId']
if ($package) {
    if ((Get-EngineFingerprintId $packageManifest['engine']) -cne $fingerprintId) {
        throw 'The package was built from a different engine fingerprint.'
    }
    if ($fingerprint['package'] -is [Collections.IDictionary] -and
        $fingerprint['package']['manifestSha256'] -cne $package.ManifestSha256) {
        throw 'The fingerprint file names a different package manifest.'
    }
}

if ($Full) {
    $impact = & (Join-Path $PSScriptRoot 'Get-NativeChangeImpact.ps1') -All -MapPath $MapPath -RepositoryRoot $repo
    $impactSource = 'full'
    $selectedIds = @($impact.targets | ForEach-Object { $_['id'] })
} else {
    $impactData = Read-JsonFile $ImpactPath
    if ($impactData['schema'] -ne 1 -or $impactData['targets'] -isnot [Collections.IList]) { throw 'Invalid impact file.' }
    $impactSource = "impact:$(Get-Sha256 $ImpactPath)"
    $selectedIds = @($impactData['targets'] | ForEach-Object { $_['id'] })
}
foreach ($id in $selectedIds) {
    if (!$map['targets'].Contains($id)) { throw "The impact selection names a target that the map does not define: $id" }
}

# Corpus documents, keyed by SHA-256.
$documents = [Collections.Generic.List[object]]::new()
$corpusSource = $null
$bundleFile = $null
if ($BundleDirectory) { $bundleFile = Join-Path $BundleDirectory 'bundle.json' }
elseif ($CorpusDirectory -and (Test-Path -LiteralPath (Join-Path $CorpusDirectory 'bundle.json') -PathType Leaf)) {
    $bundleFile = Join-Path $CorpusDirectory 'bundle.json'
}
if ($bundleFile) {
    $bundleRoot = (Resolve-Path -LiteralPath (Split-Path -Parent $bundleFile)).ProviderPath
    $bundle = Read-JsonFile $bundleFile
    if ($bundle['cases'] -isnot [Collections.IList]) { throw 'The bundle has no case list.' }
    if ($bundle.Contains('engineFingerprintId') -and $bundle['engineFingerprintId'] -cne $fingerprintId) {
        throw 'The corpus bundle was produced for a different engine fingerprint.'
    }
    $corpusSource = "bundle:$(Get-Sha256 $bundleFile)"
    foreach ($case in $bundle['cases']) {
        $relative = [string]$case['file']
        if (!$relative -or $relative.Contains('..') -or $relative.Contains(':') -or $relative.StartsWith('/')) {
            throw "Invalid bundle file path: $relative"
        }
        $path = Join-Path $bundleRoot $relative.Replace('/', '\')
        $digest = Get-Sha256 $path
        if ($digest -cne ([string]$case['sha256']).ToLowerInvariant()) { throw "Bundle document SHA-256 mismatch: $relative" }
        $documents.Add([pscustomobject]@{
            name = $relative; caseId = [string]$case['id']; path = $path
            format = ([string]$case['format']).ToLowerInvariant(); sha256 = $digest
        })
    }
} elseif ($CorpusDirectory) {
    $corpusRoot = (Resolve-Path -LiteralPath $CorpusDirectory).ProviderPath
    $corpusSource = 'directory'
    foreach ($file in Get-ChildItem -LiteralPath $corpusRoot -File -Recurse | Sort-Object FullName) {
        $extension = $file.Extension.TrimStart('.').ToLowerInvariant()
        if ($extension -cnotin 'hwp', 'hwpx') { continue }
        $documents.Add([pscustomobject]@{
            name = [IO.Path]::GetRelativePath($corpusRoot, $file.FullName).Replace('\', '/'); caseId = $null
            path = $file.FullName; format = $extension; sha256 = Get-Sha256 $file.FullName
        })
    }
    if (!$documents.Count) { throw 'The corpus directory has no .hwp or .hwpx file.' }
}
foreach ($document in $documents) {
    if ($document.format -cnotin 'hwp', 'hwpx') { throw "Unsupported corpus format: $($document.name)" }
}

# ---------------------------------------------------------------------------------------------------------
# Output folder and report skeleton.
# ---------------------------------------------------------------------------------------------------------
$out = (New-Item -ItemType Directory -Path $outputPath).FullName
$logs = (New-Item -ItemType Directory -Path (Join-Path $out 'logs')).FullName
$unverified = [Collections.Generic.List[string]]::new()
$failures = [Collections.Generic.List[string]]::new()
$executedChecks = 0
$wrapperLayer = [ordered]@{ status = 'NOT_RUN'; reason = $null; targets = @(); documents = @(); documentStatus = 'NOT_RUN'; documentReason = $null }
$appLayer = [ordered]@{ status = 'NOT_RUN'; reason = $null; targets = @(); documents = @(); documentStatus = 'NOT_RUN'; documentReason = $null }
$packageLayer = [ordered]@{ status = 'DELEGATED'; targets = @() }
$crossLayer = [Collections.Generic.List[object]]::new()

# ---------------------------------------------------------------------------------------------------------
# Cargo environment, mirroring scripts/Build-RhwpWrap.ps1.
# ---------------------------------------------------------------------------------------------------------
$triple = [string]$map['cargo']['target']
$tools = Join-Path $repo '.tools'
$localCargo = Join-Path $tools 'cargo/bin/cargo.exe'
$mingw = $MingwBinDirectory
if (!$mingw) { $mingw = Join-Path $tools 'downloads/llvm-mingw-20261117-ucrt-x86_64/bin' }
$toolchainDirectory = $RustToolchainDirectory
if (!$toolchainDirectory) { $toolchainDirectory = Join-Path $tools "rustup/toolchains/1.93.1-$triple" }
$linker = Join-Path $mingw 'x86_64-w64-mingw32-gcc.exe'
$runtimeLibraries = Join-Path $toolchainDirectory "lib/rustlib/$triple/lib/self-contained"
$localToolchain = (Test-Path -LiteralPath $localCargo -PathType Leaf) -and (Test-Path -LiteralPath $linker -PathType Leaf) -and
    (Test-Path -LiteralPath (Join-Path $runtimeLibraries 'libgcc_eh.a') -PathType Leaf)
$defaultTargetDirectory = Join-Path $repo 'build/rhwp-wrap/target'
$targetDirectory = $CargoTargetDirectory
if (!$targetDirectory) { $targetDirectory = $defaultTargetDirectory }
$targetDirectory = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($targetDirectory)
$pinnedManifest = Join-Path $repo 'build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json'
$savedEnvironment = @{}

function Set-RunEnvironment([string]$Name, [string]$Value) {
    if (!$savedEnvironment.ContainsKey($Name)) {
        $savedEnvironment[$Name] = [Environment]::GetEnvironmentVariable($Name, 'Process')
    }
    [Environment]::SetEnvironmentVariable($Name, $Value, 'Process')
}

function Get-PinnedFingerprintId {
    if (!(Test-Path -LiteralPath $pinnedManifest -PathType Leaf)) { return $null }
    $bytes = [IO.File]::ReadAllBytes($pinnedManifest)
    $pin = [Text.UTF8Encoding]::new($false, $true).GetString($bytes).TrimStart([char]0xfeff) |
        ConvertFrom-Json -AsHashtable -Depth 12
    return Get-EngineFingerprintId @{
        commit = $pin['baseCommit']; sourceId = $pin['sourceId']; patchCount = [int]$pin['patches'].Count
        sourceManifestSha256 = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    }
}

function Get-CargoArguments($Target, [string]$Verb) {
    $arguments = @($Verb) + @($map['cargo']['baseArguments'] | Where-Object { $_ -cne 'test' }) +
        @('--jobs', [string]$Jobs, '--manifest-path', (Join-Path $repo $Target['manifest']), '--target-dir', $targetDirectory)
    if ($localToolchain) { $arguments += @('--target', $triple) }
    return $arguments
}

function Invoke-CargoTarget([string]$Id) {
    $target = $map['targets'][$Id]
    $arguments = Get-CargoArguments $target 'test'
    if ($target['lib']) { $arguments += '--lib' }
    foreach ($name in $target['bins']) { $arguments += @('--bin', [string]$name) }
    foreach ($name in $target['tests']) { $arguments += @('--test', [string]$name) }
    $arguments += '--'
    foreach ($filter in $target['filters']) { $arguments += [string]$filter }
    if ($target['ignored']) { $arguments += '--ignored' }
    $arguments += '--test-threads=1'
    $run = Invoke-Tool $script:cargo $arguments $repo $CargoTimeoutSeconds $false
    $logPath = Join-Path $logs "$Id.log"
    Set-Content -LiteralPath $logPath -Encoding utf8NoBOM -NoNewline -Value ($run.Output + $run.ErrorText)
    $passed = 0; $failed = 0; $ignored = 0
    foreach ($match in [regex]::Matches($run.Output + "`n" + $run.ErrorText,
            '(?m)^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;')) {
        $passed += [int]$match.Groups[1].Value
        $failed += [int]$match.Groups[2].Value
        $ignored += [int]$match.Groups[3].Value
    }
    $status = 'FAIL'
    if ($run.TimedOut) { $status = 'TIMEOUT' }
    elseif ($run.ExitCode -eq 0 -and $failed -eq 0 -and $passed -gt 0) { $status = 'PASS' }
    elseif ($run.ExitCode -eq 0 -and $failed -eq 0 -and $ignored -gt 0) { $status = 'ONLY_IGNORED' }
    elseif ($run.ExitCode -eq 0 -and $failed -eq 0) { $status = 'NO_TESTS' }
    return [ordered]@{
        id = $Id
        command = "cargo $(@($arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' ')"
        exitCode = $run.ExitCode
        status = $status
        passed = $passed
        failed = $failed
        ignored = $ignored
        logSha256 = Get-Sha256 $logPath
    }
}

function Get-DelegatedTarget([string]$Id) {
    $target = $map['targets'][$Id]
    $command = "pwsh -NoProfile -File $($target['script'])"
    if ($target['args']) { $command += " $($target['args'])" }
    return [ordered]@{ id = $Id; status = 'DELEGATED'; command = $command; needs = @($target['needs']) }
}

$cargoIds = [ordered]@{ wrapper = @(); app = @() }
foreach ($id in $selectedIds) {
    $target = $map['targets'][$id]
    if ($target['kind'] -ceq 'cargo-test') {
        $cargoIds[[string]$target['layer']] = @($cargoIds[[string]$target['layer']]) + $id
    } elseif ($target['kind'] -ceq 'script') {
        $record = Get-DelegatedTarget $id
        if ($target['layer'] -ceq 'app') { $appLayer.targets = @($appLayer.targets) + $record }
        else { $packageLayer.targets = @($packageLayer.targets) + $record }
        $unverified.Add("$($target['layer']): script target $id is delegated and was not run by this bundle.")
    }
}

$cargoReady = $false
$buildGuard = $null
$sourceHashesBefore = @{}
foreach ($document in $documents) { $sourceHashesBefore[$document.path] = $document.sha256 }
try {
    # ---- cargo-test targets of both crates -------------------------------------------------------------
    $cargoCount = @($cargoIds.wrapper).Count + @($cargoIds.app).Count
    if ($SkipCargo) {
        foreach ($layerName in 'wrapper', 'app') {
            if (@($cargoIds[$layerName]).Count) { $unverified.Add("${layerName}: cargo-test targets were skipped (-SkipCargo).") }
        }
        $wrapperLayer.reason = 'Skipped by -SkipCargo.'
        $appLayer.reason = 'Skipped by -SkipCargo.'
    } elseif ($cargoCount) {
        $pinnedId = Get-PinnedFingerprintId
        if (!$pinnedId) {
            $failures.Add('The pinned engine is not prepared at build/rhwp-wrap/pinned-rhwp; cargo targets could not run.')
        } elseif ($pinnedId -cne $fingerprintId) {
            $failures.Add('The prepared engine under build/rhwp-wrap/pinned-rhwp has a different fingerprint; cargo targets were not run.')
        } else {
            if ($localToolchain) {
                $script:cargo = $localCargo
                Set-RunEnvironment 'RUSTUP_HOME' (Join-Path $tools 'rustup')
                Set-RunEnvironment 'CARGO_HOME' (Join-Path $tools 'cargo')
                Set-RunEnvironment 'RUSTUP_TOOLCHAIN' (Split-Path -Leaf $toolchainDirectory)
                Set-RunEnvironment 'CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER' $linker
                Set-RunEnvironment 'CC_x86_64_pc_windows_gnu' $linker
                Set-RunEnvironment 'AR_x86_64_pc_windows_gnu' (Join-Path $mingw 'x86_64-w64-mingw32-ar.exe')
                Set-RunEnvironment 'LIBRARY_PATH' ((@($runtimeLibraries, $env:LIBRARY_PATH) | Where-Object { $_ }) -join ';')
                Set-RunEnvironment 'PATH' "$mingw;$(Split-Path -Parent $localCargo);$env:PATH"
            } else {
                $script:cargo = (Get-Command cargo.exe -CommandType Application).Source
            }
            if ($targetDirectory -ieq $defaultTargetDirectory) {
                # Serialize with scripts/Build-RhwpWrap.ps1, which holds this lock while it builds.
                $buildGuard = [IO.File]::Open((Join-Path $repo 'build/rhwp-wrap/build.lock'), [IO.FileMode]::OpenOrCreate,
                    [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
            }
            $cargoReady = $true
            foreach ($layerName in 'wrapper', 'app') {
                $records = @(foreach ($id in $cargoIds[$layerName]) { Invoke-CargoTarget $id })
                foreach ($record in $records) {
                    $executedChecks++
                    if ($record.status -cin 'FAIL', 'TIMEOUT', 'NO_TESTS') {
                        $failures.Add("${layerName}: cargo target $($record.id) ended with $($record.status).")
                    } elseif ($record.status -ceq 'ONLY_IGNORED') {
                        $unverified.Add("${layerName}: cargo target $($record.id) matched only ignored tests.")
                    }
                }
                if ($layerName -ceq 'wrapper') { $wrapperLayer.targets = $records }
                else { $appLayer.targets = @($appLayer.targets) + $records }
            }
        }
    }

    # ---- wrapper-only probe on the same documents ------------------------------------------------------
    $probeResults = @{}
    if (!$documents.Count) {
        $wrapperLayer.documentReason = 'No corpus was supplied.'
        $appLayer.documentReason = 'No corpus was supplied.'
        $unverified.Add('wrapper and app: no corpus document was checked.')
    } elseif ($SkipWrapperProbe) {
        $wrapperLayer.documentReason = 'Skipped by -SkipWrapperProbe.'
        $unverified.Add('wrapper: the same-document probe was skipped (-SkipWrapperProbe).')
    } elseif (!$localToolchain) {
        $wrapperLayer.documentReason = 'The local GNU Rust toolchain (.tools or -RustToolchainDirectory and -MingwBinDirectory) was not found.'
        $unverified.Add('wrapper: the same-document probe needs the local GNU Rust toolchain.')
    } else {
        $rlib = $WrapperRlib
        if (!$rlib -and $cargoReady) {
            # Ask Cargo for the library it builds for this lock, so a shared cache cannot supply a stale rlib.
            $wrapperTarget = @{ manifest = 'engine/rhwp-wrap/Cargo.toml' }
            $buildArguments = (Get-CargoArguments $wrapperTarget 'build') + @('--lib', '--message-format=json')
            $build = Invoke-Tool $script:cargo $buildArguments $repo $CargoTimeoutSeconds $false
            Set-Content -LiteralPath (Join-Path $logs 'wrapper-probe-cargo-build.log') -Encoding utf8NoBOM -NoNewline -Value $build.ErrorText
            if ($build.ExitCode -eq 0) {
                foreach ($line in ($build.Output -split "`r?`n")) {
                    if (!$line.StartsWith('{')) { continue }
                    $message = ConvertFrom-JsonText $line
                    if ($message -and $message['reason'] -ceq 'compiler-artifact' -and
                        ([string]$message['target']['name']).Replace('-', '_') -ceq 'rhwp_wrap') {
                        $rlib = @($message['filenames'] | Where-Object { $_ -like '*.rlib' }) | Select-Object -First 1
                    }
                }
            }
        }
        $rustc = Join-Path $toolchainDirectory 'bin/rustc.exe'
        if (!$rlib -or !(Test-Path -LiteralPath $rlib -PathType Leaf)) {
            $wrapperLayer.documentReason = 'No wrapper rlib was resolved. Pass -WrapperRlib or run without -SkipCargo.'
            $unverified.Add('wrapper: the same-document probe had no wrapper rlib.')
        } elseif (!(Test-Path -LiteralPath $rustc -PathType Leaf)) {
            $wrapperLayer.documentReason = 'rustc.exe was not found in the Rust toolchain directory.'
            $unverified.Add('wrapper: the same-document probe had no rustc.')
        } else {
            $probeDirectory = (New-Item -ItemType Directory -Path (Join-Path $out 'wrapper-probe')).FullName
            $probeInput = (New-Item -ItemType Directory -Path (Join-Path $probeDirectory 'input')).FullName
            $probeBroken = (New-Item -ItemType Directory -Path (Join-Path $probeDirectory 'truncated')).FullName
            $probeSaved = (New-Item -ItemType Directory -Path (Join-Path $probeDirectory 'saved')).FullName
            $probeBrokenSaved = (New-Item -ItemType Directory -Path (Join-Path $probeDirectory 'truncated-saved')).FullName
            foreach ($document in $documents) {
                $copy = Join-Path $probeInput "$($document.sha256).$($document.format)"
                if (!(Test-Path -LiteralPath $copy)) {
                    [IO.File]::Copy($document.path, $copy)
                    $bytes = [IO.File]::ReadAllBytes($document.path)
                    $keep = [Math]::Max(1, [Math]::Min(512, [int][Math]::Floor($bytes.Length / 2)))
                    [IO.File]::WriteAllBytes((Join-Path $probeBroken "$($document.sha256).$($document.format)"), $bytes[0..($keep - 1)])
                }
            }
            $deps = Join-Path $targetDirectory "$triple/debug/deps"
            $rustcArguments = @('--edition=2021', '--target', $triple, '-Cstrip=debuginfo', '-Ccodegen-units=4',
                "-Clinker=$linker", '-L', "dependency=$deps", '-L', "dependency=$(Join-Path $targetDirectory 'debug/deps')",
                '-L', "dependency=$(Split-Path -Parent $rlib)")
            $nativeRoot = Join-Path $targetDirectory "$triple/debug/build"
            if (Test-Path -LiteralPath $nativeRoot -PathType Container) {
                foreach ($native in Get-ChildItem -LiteralPath $nativeRoot -Directory) {
                    $nativeOut = Join-Path $native.FullName 'out'
                    if ((Test-Path -LiteralPath $nativeOut -PathType Container) -and
                        (Get-ChildItem -LiteralPath $nativeOut -File -Include '*.a', '*.lib' -Recurse -Depth 0 | Select-Object -First 1)) {
                        $rustcArguments += @('-L', "native=$nativeOut")
                    }
                }
            }
            $probeExecutable = Join-Path $probeDirectory 'r15-corpus-roundtrip.exe'
            $rustcArguments += @('--extern', "rhwp_wrap=$rlib",
                (Join-Path $PSScriptRoot 'native-verification/r15_corpus_roundtrip.rs'), '-o', $probeExecutable)
            Set-RunEnvironment 'PATH' "$mingw;$env:PATH"
            Set-RunEnvironment 'LIBRARY_PATH' $runtimeLibraries
            $compile = Invoke-Tool $rustc $rustcArguments $probeDirectory $CargoTimeoutSeconds $false
            Set-Content -LiteralPath (Join-Path $logs 'wrapper-probe-build.log') -Encoding utf8NoBOM -NoNewline -Value ($compile.Output + $compile.ErrorText)
            if ($compile.ExitCode -ne 0 -or !(Test-Path -LiteralPath $probeExecutable -PathType Leaf)) {
                $wrapperLayer.documentStatus = 'FAIL'
                $wrapperLayer.documentReason = 'The wrapper probe did not compile. See logs/wrapper-probe-build.log.'
                $failures.Add('wrapper: the same-document probe did not compile.')
            } else {
                $wrapperLayer.probe = [ordered]@{
                    sourceSha256 = Get-Sha256 (Join-Path $PSScriptRoot 'native-verification/r15_corpus_roundtrip.rs')
                    wrapperRlibSha256 = Get-Sha256 $rlib
                    executableSha256 = Get-Sha256 $probeExecutable
                }
                foreach ($pass in @(@{ Input = $probeInput; Saved = $probeSaved; Broken = $false },
                        @{ Input = $probeBroken; Saved = $probeBrokenSaved; Broken = $true })) {
                    $run = Invoke-Tool $probeExecutable @($pass.Input, $pass.Saved) $probeDirectory $CargoTimeoutSeconds $false
                    $suffix = 'normal'
                    if ($pass.Broken) { $suffix = 'truncated' }
                    Set-Content -LiteralPath (Join-Path $logs "wrapper-probe-$suffix.log") -Encoding utf8NoBOM -NoNewline -Value ($run.Output + $run.ErrorText)
                    if ($run.ExitCode -ne 0) { $failures.Add("wrapper: the probe exited $($run.ExitCode) on the $suffix documents."); continue }
                    foreach ($line in ($run.Output -split "`r?`n")) {
                        $record = ConvertFrom-JsonText $line
                        if (!$record) { continue }
                        $digest = [IO.Path]::GetFileNameWithoutExtension([string]$record['name'])
                        if (!$probeResults.ContainsKey($digest)) { $probeResults[$digest] = @{} }
                        $probeResults[$digest][$suffix] = $record
                        if ($record['saved']) {
                            $record['savedSha256'] = Get-Sha256 (Join-Path $pass.Saved ([string]$record['saved']))
                        }
                    }
                }
                $wrapperDocuments = foreach ($document in $documents) {
                    $normal = $null; $broken = $null
                    if ($probeResults.ContainsKey($document.sha256)) {
                        $normal = $probeResults[$document.sha256]['normal']
                        $broken = $probeResults[$document.sha256]['truncated']
                    }
                    $entry = [ordered]@{
                        sha256 = $document.sha256; name = $document.name; format = $document.format
                        opened = $false; pageCount = $null; savedSha256 = $null; reopenPageCount = $null
                        sourcePreserved = $false; error = 'No probe record.'; truncatedRejected = $false; ok = $false
                    }
                    if ($normal) {
                        $entry.opened = [bool]$normal['opened']
                        $entry.pageCount = $normal['pageCount']
                        $entry.savedSha256 = $normal['savedSha256']
                        $entry.reopenPageCount = $normal['reopenPageCount']
                        $entry.sourcePreserved = [bool]$normal['sourcePreserved']
                        $entry.error = $normal['error']
                    }
                    if ($broken) { $entry.truncatedRejected = !([bool]$broken['opened']) }
                    $entry.ok = $entry.opened -and $entry.sourcePreserved -and !$entry.error -and
                        $null -ne $entry.pageCount -and $entry.pageCount -eq $entry.reopenPageCount -and $entry.truncatedRejected
                    if (!$entry.ok) { $failures.Add("wrapper: document $($document.name) failed the wrapper round trip.") }
                    $executedChecks++
                    $entry
                }
                $wrapperLayer.documents = @($wrapperDocuments)
                $wrapperLayer.documentStatus = 'PASS'
                if (@($wrapperLayer.documents | Where-Object { !$_.ok }).Count) { $wrapperLayer.documentStatus = 'FAIL' }
            }
        }
    }

    # ---- editor real path through the packaged CLI ------------------------------------------------------
    if ($documents.Count -and !$package) {
        $appLayer.documentReason = 'No verified package was supplied.'
        $unverified.Add('app: the packaged CLI real path was not run because no package was supplied.')
    } elseif ($documents.Count) {
        $cli = Join-Path $package.Directory 'jueony-doc.exe'
        if (!(Test-Path -LiteralPath $cli -PathType Leaf)) {
            $appLayer.documentStatus = 'FAIL'
            $appLayer.documentReason = 'The package does not include jueony-doc.exe.'
            $failures.Add('app: the package has no jueony-doc.exe.')
        } else {
            $cliSha256 = Get-Sha256 $cli
            $appLayer.cliSha256 = $cliSha256
            $documentRoot = (New-Item -ItemType Directory -Path (Join-Path $out 'documents')).FullName
            $seen = @{}
            $appDocuments = foreach ($document in $documents) {
                if ($seen.ContainsKey($document.sha256)) { continue }
                $seen[$document.sha256] = $true
                $directory = (New-Item -ItemType Directory -Path (Join-Path $documentRoot $document.sha256)).FullName
                $format = $document.format
                $other = 'hwp'
                if ($format -ceq 'hwp') { $other = 'hwpx' }
                $normal = [Collections.Generic.List[object]]::new()
                $expected = [Collections.Generic.List[object]]::new()
                $pageCount = $null

                $step = [ordered]@{ step = 'inspect'; exitCode = $null; ok = $false; outputSha256 = $null; detail = $null }
                $run = Invoke-Tool $cli @('inspect', $document.path) $directory $TimeoutSeconds $true
                $step.exitCode = $run.ExitCode
                $info = ConvertFrom-JsonText $run.Output
                if ($run.ExitCode -eq 0 -and $info -and $info['format'] -ceq $format -and $info['page_count'] -ge 1) {
                    $step.ok = $true
                    $pageCount = [int]$info['page_count']
                    $step.detail = "page_count=$pageCount"
                } else { $step.detail = Get-Diagnostic $run }
                $normal.Add($step)

                if ($step.ok) {
                    $step = [ordered]@{ step = 'inspect-page-1'; exitCode = $null; ok = $false; outputSha256 = $null; detail = $null }
                    $run = Invoke-Tool $cli @('inspect', $document.path, '1') $directory $TimeoutSeconds $true
                    $step.exitCode = $run.ExitCode
                    $info = ConvertFrom-JsonText $run.Output
                    if ($run.ExitCode -eq 0 -and $info -and $info['pages'] -is [Collections.IList] -and $info['pages'].Count -eq 1) {
                        $step.ok = $true
                        $step.detail = "width_dip=$($info['pages'][0]['width_dip']) height_dip=$($info['pages'][0]['height_dip'])"
                    } else { $step.detail = Get-Diagnostic $run }
                    $normal.Add($step)

                    $step = [ordered]@{ step = 'audit'; exitCode = $null; ok = $false; outputSha256 = $null; detail = $null }
                    $range = "1-$([Math]::Min($pageCount, 32))"
                    if ($pageCount -eq 1) { $range = '1' }
                    $run = Invoke-Tool $cli @('audit', $document.path, $range) $directory $TimeoutSeconds $true
                    $step.exitCode = $run.ExitCode
                    $info = ConvertFrom-JsonText $run.Output
                    if ($run.ExitCode -eq 0 -and $info -and $info['source_page_count'] -eq $pageCount -and $info['issues'] -is [Collections.IList]) {
                        $step.ok = $true
                        $step.detail = "range=$range issues=$($info['issues'].Count) truncated=$($info['truncated'])"
                    } else { $step.detail = Get-Diagnostic $run }
                    $normal.Add($step)

                    foreach ($save in @(@{ Name = 'save-same-format'; Extension = $format }, @{ Name = 'convert-other-format'; Extension = $other })) {
                        $step = [ordered]@{ step = $save.Name; exitCode = $null; ok = $false; outputSha256 = $null; detail = $null }
                        $target = Join-Path $directory "$($save.Name).$($save.Extension)"
                        $run = Invoke-Tool $cli @('convert', $document.path, $target) $directory $TimeoutSeconds $true
                        $step.exitCode = $run.ExitCode
                        $info = ConvertFrom-JsonText $run.Output
                        if ($run.ExitCode -eq 0 -and $info -and $info['format'] -ceq $save.Extension -and
                            $info['source_format'] -ceq $format -and (Test-Path -LiteralPath $target -PathType Leaf)) {
                            $step.outputSha256 = Get-Sha256 $target
                            $reopen = Invoke-Tool $cli @('inspect', $target) $directory $TimeoutSeconds $true
                            $reopened = ConvertFrom-JsonText $reopen.Output
                            if ($reopen.ExitCode -eq 0 -and $reopened -and $reopened['format'] -ceq $save.Extension) {
                                $step.detail = "reopen_page_count=$($reopened['page_count'])"
                                $step.ok = ($reopened['page_count'] -eq $pageCount)
                                if (!$step.ok) { $step.detail += " expected=$pageCount" }
                            } else { $step.detail = "reopen failed: $(Get-Diagnostic $reopen)" }
                        } elseif ($run.ExitCode -eq 1 -and !(Test-Path -LiteralPath $target)) {
                            # The engine refused the save and published nothing. Accepted only when listed.
                            $step.detail = "refused: $(Get-Diagnostic $run)"
                            $step.ok = ($document.name -cin $AllowedConvertRefusal) -or ($document.sha256 -cin $AllowedConvertRefusal)
                            if ($step.ok) { $step.detail += ' (allowed refusal)' }
                        } else { $step.detail = Get-Diagnostic $run }
                        $normal.Add($step)
                    }

                    $step = [ordered]@{ step = 'export-pdf-page-1'; exitCode = $null; ok = $false; outputSha256 = $null; detail = $null }
                    $pdf = Join-Path $directory 'page-1.pdf'
                    $run = Invoke-Tool $cli @('export-pdf', $document.path, $pdf, '1') $directory $TimeoutSeconds $true
                    $step.exitCode = $run.ExitCode
                    $pdfHash = $null
                    if ($run.ExitCode -eq 0 -and (Test-Path -LiteralPath $pdf -PathType Leaf)) {
                        $pdfHash = Get-Sha256 $pdf
                        $step.outputSha256 = $pdfHash
                        $head = [byte[]]::new(5)
                        $stream = [IO.File]::OpenRead($pdf)
                        try { $null = $stream.Read($head, 0, 5) } finally { $stream.Dispose() }
                        $step.ok = ([Text.Encoding]::ASCII.GetString($head) -ceq '%PDF-')
                        $step.detail = 'signature=%PDF-'
                        if ($step.ok -and $PdfInfo) {
                            $pages = Invoke-Tool $PdfInfo @($pdf) $directory $TimeoutSeconds $true
                            $step.ok = ($pages.ExitCode -eq 0 -and $pages.Output -match '(?m)^Pages:\s+1\s*$')
                            $step.detail += " pdfinfo_exit=$($pages.ExitCode)"
                        }
                    } else { $step.detail = Get-Diagnostic $run }
                    $normal.Add($step)

                    # Expected failures on the same document.
                    $step = [ordered]@{ step = 'range-beyond-document'; expectedExit = 2; exitCode = $null; ok = $false; detail = $null }
                    $beyond = Join-Path $directory 'beyond.pdf'
                    $run = Invoke-Tool $cli @('export-pdf', $document.path, $beyond, [string]($pageCount + 1)) $directory $TimeoutSeconds $true
                    $step.exitCode = $run.ExitCode
                    $step.detail = Get-Diagnostic $run
                    $step.ok = ($run.ExitCode -eq 2 -and !(Test-Path -LiteralPath $beyond))
                    $expected.Add($step)

                    $step = [ordered]@{ step = 'existing-output'; expectedExit = 1; exitCode = $null; ok = $false; detail = $null }
                    if ($pdfHash) {
                        $run = Invoke-Tool $cli @('export-pdf', $document.path, $pdf, '1') $directory $TimeoutSeconds $true
                        $step.exitCode = $run.ExitCode
                        $step.detail = Get-Diagnostic $run
                        $step.ok = ($run.ExitCode -eq 1 -and (Get-Sha256 $pdf) -ceq $pdfHash)
                    } else { $step.detail = 'NOT_RUN: no exported PDF to protect.' }
                    $expected.Add($step)

                    $bytes = [IO.File]::ReadAllBytes($document.path)
                    $keep = [Math]::Max(1, [Math]::Min(512, [int][Math]::Floor($bytes.Length / 2)))
                    $broken = Join-Path $directory "truncated.$format"
                    [IO.File]::WriteAllBytes($broken, $bytes[0..($keep - 1)])
                    $brokenHash = Get-Sha256 $broken

                    $step = [ordered]@{ step = 'truncated-source-inspect'; expectedExit = 1; exitCode = $null; ok = $false; detail = $null }
                    $run = Invoke-Tool $cli @('inspect', $broken) $directory $TimeoutSeconds $true
                    $step.exitCode = $run.ExitCode
                    $step.detail = Get-Diagnostic $run
                    $step.ok = ($run.ExitCode -eq 1 -and !$run.Output.Trim())
                    $expected.Add($step)

                    $step = [ordered]@{ step = 'truncated-source-convert'; expectedExit = 1; exitCode = $null; ok = $false; detail = $null }
                    $never = Join-Path $directory "truncated-out.$other"
                    $run = Invoke-Tool $cli @('convert', $broken, $never) $directory $TimeoutSeconds $true
                    $step.exitCode = $run.ExitCode
                    $step.detail = Get-Diagnostic $run
                    $step.ok = ($run.ExitCode -eq 1 -and !(Test-Path -LiteralPath $never) -and (Get-Sha256 $broken) -ceq $brokenHash)
                    $expected.Add($step)
                }

                $ok = !@($normal | Where-Object { !$_.ok }).Count -and $expected.Count -gt 0 -and !@($expected | Where-Object { !$_.ok }).Count
                if (!$ok) { $failures.Add("app: document $($document.name) failed the packaged CLI real path.") }
                $executedChecks++
                [ordered]@{
                    sha256 = $document.sha256; name = $document.name; format = $format; pageCount = $pageCount
                    normal = @($normal); failures = @($expected); ok = $ok
                }
            }
            $appLayer.documents = @($appDocuments)
            $appLayer.documentStatus = 'PASS'
            if (@($appLayer.documents | Where-Object { !$_.ok }).Count) { $appLayer.documentStatus = 'FAIL' }
            if ((Get-Sha256 $cli) -cne $cliSha256) { $failures.Add('app: the packaged CLI changed during the run.') }
        }
    }

    # ---- the same document must report the same page count in both layers ------------------------------
    foreach ($entry in $wrapperLayer.documents) {
        $appEntry = @($appLayer.documents | Where-Object { $_.sha256 -ceq $entry.sha256 }) | Select-Object -First 1
        if (!$appEntry -or $null -eq $entry.pageCount -or $null -eq $appEntry.pageCount) { continue }
        $same = ($entry.pageCount -eq $appEntry.pageCount)
        $crossLayer.Add([ordered]@{
            sha256 = $entry.sha256; wrapperPageCount = $entry.pageCount; appPageCount = $appEntry.pageCount; ok = $same
        })
        if (!$same) { $failures.Add("cross-layer: wrapper and editor page counts differ for $($entry.name).") }
    }
} finally {
    if ($buildGuard) { $buildGuard.Dispose() }
    foreach ($name in $savedEnvironment.Keys) { [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name], 'Process') }
}

# ---------------------------------------------------------------------------------------------------------
# Inputs must be unchanged.
# ---------------------------------------------------------------------------------------------------------
$inputsPreserved = $true
foreach ($path in $sourceHashesBefore.Keys) {
    if ((Get-Sha256 $path) -cne $sourceHashesBefore[$path]) {
        $inputsPreserved = $false
        $failures.Add("A corpus source changed during the run: $path")
    }
}
if ($package) {
    try {
        $null = & (Join-Path $PSScriptRoot 'Package-NativeEditor.ps1') -VerifyDirectory $package.Directory `
            -ExpectedManifestSha256 $package.ManifestSha256
    } catch {
        $inputsPreserved = $false
        $failures.Add("The package no longer verifies: $($_.Exception.Message)")
    }
}

# ---------------------------------------------------------------------------------------------------------
# Hangul comparison results. Reported separately; never folded into the automated status.
# ---------------------------------------------------------------------------------------------------------
function Read-HancomResult([string]$Path, [string]$Kind) {
    $record = [ordered]@{ kind = $Kind; status = 'NOT_RUN'; reason = 'No result was supplied.'; resultSha256 = $null
        hancom = $null; casesByStatus = [ordered]@{}; casesOutsideCorpus = 0 }
    if (!$Path) { return $record }
    $record.resultSha256 = Get-Sha256 $Path
    $data = $null
    try { $data = Read-JsonFile $Path } catch { $data = $null }
    if ($data -isnot [Collections.IDictionary] -or $data['schema'] -ne 1 -or $data['kind'] -cne $Kind -or
        $data['cases'] -isnot [Collections.IList]) {
        $record.status = 'FINGERPRINT_MISMATCH'
        $record.reason = "The file is not a schema 1 $Kind result."
        return $record
    }
    if ($data['engineFingerprintId'] -cne $fingerprintId) {
        $record.status = 'FINGERPRINT_MISMATCH'
        $record.reason = 'The Hangul result was produced for a different engine fingerprint.'
        return $record
    }
    $currentManifest = $null
    if ($package) { $currentManifest = $package.ManifestSha256 }
    elseif ($fingerprint['package'] -is [Collections.IDictionary]) { $currentManifest = $fingerprint['package']['manifestSha256'] }
    if (!$currentManifest -or $data['package'] -isnot [Collections.IDictionary] -or
        ([string]$data['package']['manifestSha256']).ToLowerInvariant() -cne $currentManifest) {
        $record.status = 'FINGERPRINT_MISMATCH'
        $record.reason = 'The Hangul result names a different package manifest, or no package was supplied to compare.'
        return $record
    }
    if ($data['status'] -cnotin 'HANCOM_AUDIT_PASS', 'HANCOM_AUDIT_DIFF', 'HANCOM_AUDIT_FAIL', 'NOT_RUN') {
        $record.status = 'HANCOM_AUDIT_FAIL'
        $record.reason = 'The Hangul result has an unknown status.'
        return $record
    }
    $record.status = [string]$data['status']
    $record.reason = $null
    $record.hancom = $data['hancom']
    $known = @{}
    foreach ($document in $documents) { $known[$document.sha256] = $true }
    foreach ($case in $data['cases']) {
        $caseStatus = [string]$case['status']
        if (!$record.casesByStatus.Contains($caseStatus)) { $record.casesByStatus[$caseStatus] = 0 }
        $record.casesByStatus[$caseStatus]++
        if ($documents.Count -and !$known.ContainsKey(([string]$case['sourceSha256']).ToLowerInvariant())) { $record.casesOutsideCorpus++ }
    }
    return $record
}

$n041 = Read-HancomResult $HancomN041Result 'n041-roundtrip'
$n042 = Read-HancomResult $HancomN042Result 'n042-print'
$hancomStatus = 'HANCOM_AUDIT_PASS'
foreach ($candidate in 'FINGERPRINT_MISMATCH', 'HANCOM_AUDIT_FAIL', 'HANCOM_AUDIT_DIFF', 'NOT_RUN') {
    if ($n041.status -ceq $candidate -or $n042.status -ceq $candidate) { $hancomStatus = $candidate; break }
}
foreach ($record in $n041, $n042) {
    if ($record.status -cne 'HANCOM_AUDIT_PASS') { $unverified.Add("hancom: $($record.kind) is $($record.status). $($record.reason)".Trim()) }
}

# ---------------------------------------------------------------------------------------------------------
# Status and report.
# ---------------------------------------------------------------------------------------------------------
if (!$executedChecks) { $failures.Add('No automated check ran.') }
foreach ($layer in $wrapperLayer, $appLayer) {
    $records = @($layer.targets | Where-Object { $_.status -cne 'DELEGATED' })
    if ($records.Count) {
        $layer.status = 'PASS'
        if (@($records | Where-Object { $_.status -cin 'FAIL', 'TIMEOUT', 'NO_TESTS' }).Count) { $layer.status = 'FAIL' }
    }
}
$automatedStatus = 'AUTOMATED_PASS'
if ($failures.Count) { $automatedStatus = 'AUTOMATED_FAIL' }

$report = [ordered]@{
    schema = 1
    createdUtc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    fingerprint = $fingerprint
    impact = [ordered]@{ source = $impactSource; mapSha256 = Get-Sha256 $MapPath; targets = $selectedIds }
    corpus = [ordered]@{ source = $corpusSource; documentCount = $documents.Count }
    layers = [ordered]@{
        wrapper = $wrapperLayer
        app = $appLayer
        package = $packageLayer
        hancom = [ordered]@{ n041 = $n041; n042 = $n042 }
    }
    crossLayer = @($crossLayer)
    inputsPreserved = $inputsPreserved
    automatedStatus = $automatedStatus
    automatedFailures = @($failures)
    hancomStatus = $hancomStatus
    unverified = @($unverified)
}
$report | ConvertTo-Json -Depth 14 | Set-Content -LiteralPath (Join-Path $out 'integrated-regression.json') -Encoding utf8NoBOM

$lines = @(
    '# Integrated regression'
    ''
    "- Engine fingerprint: ``$fingerprintId``"
    "- Engine: commit ``$($fingerprint['engine']['commit'])``, source ``$($fingerprint['engine']['sourceId'])``, patches $($fingerprint['engine']['patchCount'])"
    "- Automated status: **$automatedStatus**"
    "- Hangul status (reported separately): **$hancomStatus**"
    "- Corpus documents: $($documents.Count)"
    ''
    '| Layer | Targets run | Document check |'
    '| --- | --- | --- |'
    "| wrapper | $(@($wrapperLayer.targets).Count) ($($wrapperLayer.status)) | $($wrapperLayer.documentStatus) |"
    "| app | $(@($appLayer.targets | Where-Object { $_.status -cne 'DELEGATED' }).Count) ($($appLayer.status)) | $($appLayer.documentStatus) |"
    "| package | $(@($packageLayer.targets).Count) delegated | - |"
    "| hancom | n041 $($n041.status), n042 $($n042.status) | - |"
    ''
)
if ($failures.Count) {
    $lines += '## Automated failures'
    $lines += ''
    $lines += @($failures | ForEach-Object { "- $_" })
    $lines += ''
}
if ($unverified.Count) {
    $lines += '## Not verified by this run'
    $lines += ''
    $lines += @($unverified | ForEach-Object { "- $_" })
    $lines += ''
}
Set-Content -LiteralPath (Join-Path $out 'integrated-regression.md') -Encoding utf8NoBOM -Value $lines

[pscustomobject]@{
    OutputDirectory = $out
    EngineFingerprintId = $fingerprintId
    AutomatedStatus = $automatedStatus
    HancomStatus = $hancomStatus
    Unverified = @($unverified)
}
if ($automatedStatus -cne 'AUTOMATED_PASS') {
    throw "Integrated regression failed: $($failures -join ' | ')"
}
