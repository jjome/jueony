#requires -Version 7.0
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ScratchDirectory)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The portable package regression test targets Windows.' }

function Assert-Condition([bool]$Condition, [string]$Message) {
    if (!$Condition) { throw $Message }
}

function Assert-Failure([scriptblock]$Action, [string]$Message) {
    try { $null = & $Action } catch {
        if ($_.Exception.Message -like "*$Message*") { return }
        throw
    }
    throw "Expected a failure containing: $Message"
}

function Write-TestPe([string]$Path, [int]$Subsystem, [uint16]$Machine = 0x8664) {
    # A header fixture only. No code or real executable data is needed by the validator.
    $bytes = [byte[]]::new(512)
    $stream = [IO.MemoryStream]::new($bytes)
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $writer.Write([uint16]0x5a4d)
        $stream.Position = 60
        $writer.Write([uint32]64)
        $writer.Write([uint32]0x4550)
        $writer.Write($Machine)
        $writer.Write([uint16]1)
        $stream.Position += 12
        $writer.Write([uint16]112)
        $writer.Write([uint16]0x0002)
        $writer.Write([uint16]0x020b)
        $stream.Position += 66
        $writer.Write([uint16]$Subsystem)
    } finally { $writer.Dispose() }
    [IO.File]::WriteAllBytes($Path, $bytes)
}

function File-Hash([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

$packager = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$repo = Split-Path -Parent $PSScriptRoot
$scratch = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($ScratchDirectory)
if (Test-Path -LiteralPath $scratch) { throw "Choose a new scratch directory: $scratch" }
New-Item -Path $scratch -ItemType Directory | Out-Null
$release = Join-Path $scratch 'release'
$engine = Join-Path $scratch 'prepared-engine'
$svg = Join-Path $engine 'vendor/svg2pdf'
New-Item -Path $release, $svg -ItemType Directory -Force | Out-Null
$editor = Join-Path $release 'jueony-editor-native.exe'
$cli = Join-Path $release 'jueony-doc.exe'
Write-TestPe $editor 2
Write-TestPe $cli 3
$rustLicense = Join-Path $scratch 'rust copyright.html'
'Synthetic Rust notice' | Set-Content -LiteralPath $rustLicense
foreach ($name in @('LICENSE', 'THIRD_PARTY_LICENSES.md')) {
    "Synthetic engine $name" | Set-Content -LiteralPath (Join-Path $engine $name)
}
foreach ($name in @('LICENSE-APACHE', 'LICENSE-MIT', 'NOTICE')) {
    "Synthetic svg2pdf $name" | Set-Content -LiteralPath (Join-Path $svg $name)
}
$engineManifest = Join-Path $engine '.jueony-prepared.json'
$sourceCommit = '1' * 40
$sourceId = '2' * 16
[ordered]@{
    patches = @([ordered]@{ name = 'test.patch'; sha256 = '3' * 64 })
    baseCommit = $sourceCommit
    sourceId = $sourceId
} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $engineManifest
$receiptPath = Join-Path $scratch 'release build.json'
$receipt = [ordered]@{
    action = 'build'
    component = 'editor'
    profile = 'release'
    target = 'x86_64-pc-windows-gnu'
    engineCommit = $sourceCommit
    sourceId = $sourceId
    patchCount = 1
    sourceManifestSha256 = File-Hash $engineManifest
    cargoLockSha256 = File-Hash (Join-Path $repo 'apps/editor-native/Cargo.lock')
}
$receipt | ConvertTo-Json | Set-Content -LiteralPath $receiptPath

$sourceHashes = @{}
foreach ($sourceFile in @(Get-ChildItem -LiteralPath $scratch -Recurse -File -Force)) {
    $sourceHashes[$sourceFile.FullName] = File-Hash $sourceFile.FullName
}
$options = @{
    ReleaseDirectory = $release
    EngineDirectory = $engine
    BuildEvidence = $receiptPath
    RustCopyright = $rustLicense
    Version = '0.1.0-test.1'
    IncludeCommandLine = $true
}
$first = Join-Path $scratch 'first package'
$second = Join-Path $scratch '둘째 package'
$one = & $packager @options -OutputDirectory $first
$two = & $packager @options -OutputDirectory $second
Assert-Condition ($one.ManifestSha256 -ceq $two.ManifestSha256) 'Package manifest data was not deterministic.'
Assert-Condition ($one.Target -ceq 'x86_64-pc-windows-gnu') 'Wrong target in result.'
$verified = & $packager -VerifyDirectory $first -ExpectedManifestSha256 $one.ManifestSha256
Assert-Condition ($verified.ManifestSha256 -ceq $one.ManifestSha256) 'Trusted-digest verification failed.'
$kitBuilder = Join-Path $PSScriptRoot 'New-NativeEditorOfflineKit.ps1'
$kitPath = Join-Path $scratch '오프라인 키트'
Assert-Failure { & $kitBuilder -PackageDirectory $first -ExpectedManifestSha256 ('0' * 64) -OutputDirectory $kitPath } 'differs from the expected digest'
Assert-Condition (!(Test-Path -LiteralPath $kitPath)) 'A digest mismatch published a kit.'
$kit = & $kitBuilder -PackageDirectory $first -ExpectedManifestSha256 $one.ManifestSha256 -OutputDirectory $kitPath
Assert-Condition (!(Test-Path -LiteralPath (Join-Path $kitPath 'poppler'))) 'The default kit included Poppler.'
$popplerInput = (New-Item -Path (Join-Path $scratch 'poppler fixture') -ItemType Directory).FullName
'Synthetic tool bytes' | Set-Content -LiteralPath (Join-Path $popplerInput 'pdftotext.exe')
'Synthetic notices' | Set-Content -LiteralPath (Join-Path $popplerInput 'THIRD_PARTY_NOTICES.txt')
$popplerManifest = Join-Path $popplerInput 'poppler.json'
@{schema=1;files=@(Get-ChildItem -LiteralPath $popplerInput -File | ForEach-Object {
    @{name=$_.Name;sha256=File-Hash $_.FullName}
})} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $popplerManifest
$optional = @{
    PackageDirectory=$first; ExpectedManifestSha256=$one.ManifestSha256
    PopplerDirectory=$popplerInput; ExpectedPopplerManifestSha256=(File-Hash $popplerManifest)
}
$optionalPath = Join-Path $scratch 'kit with Poppler'
$withPoppler = & $kitBuilder @optional -OutputDirectory $optionalPath
Assert-Condition ($withPoppler.PopplerManifestSha256 -ceq $optional.ExpectedPopplerManifestSha256) 'Poppler manifest was not preserved.'
$copiedTool = Join-Path $optionalPath 'poppler/pdftotext.exe'
Assert-Condition ((File-Hash $copiedTool) -ceq (File-Hash (Join-Path $popplerInput 'pdftotext.exe'))) 'Poppler tool was not copied verbatim.'
# Exercise the institution shortcut without configuring the caller's extractor.
$institutionPolicy = Join-Path $scratch 'institution-poppler-policy.json'
'{"version":1,"rules":[]}' | Set-Content -LiteralPath $institutionPolicy -Encoding utf8NoBOM
$managedInputs = $optional + @{ InstitutionPolicyPath = $institutionPolicy; IncludeInstitutionTools = $true }
$declaration = & (Join-Path $PSScriptRoot 'New-NativeEditorInstitutionDeclaration.ps1') @managedInputs `
    -OutputPath (Join-Path $scratch 'institution-poppler-declaration.json')
$managed = & $kitBuilder @managedInputs -InstitutionDeclaration $declaration.Path -ExpectedInstitutionDeclarationSha256 $declaration.Sha256 `
    -OutputDirectory (Join-Path $scratch 'managed kit with Poppler')
$preflight = & $managed.InstitutionLauncher -Declaration $declaration.Path -ExpectedDeclarationSha256 $declaration.Sha256 `
    -InstallRoot $scratch -CheckOnly
Assert-Condition ($preflight.Install.PdfTextTool -ceq (Join-Path $managed.PopplerDirectory 'pdftotext.exe')) 'Institution shortcut did not select its verified Poppler.'
'Changed fixture' | Set-Content -LiteralPath (Join-Path $popplerInput 'pdftotext.exe')
$rejectedOptional = Join-Path $scratch 'rejected Poppler kit'
Assert-Failure { & $kitBuilder @optional -OutputDirectory $rejectedOptional } 'Poppler file SHA-256 mismatch'
Assert-Condition (!(Test-Path -LiteralPath $rejectedOptional)) 'A tampered Poppler dependency published a kit.'
$installRoot = (New-Item -Path (Join-Path $scratch 'kit install') -ItemType Directory).FullName
$installed = & $kit.Installer -PackageDirectory $kit.PackageDirectory -ExpectedManifestSha256 $one.ManifestSha256 -InstallRoot $installRoot
Assert-Condition ($null -eq $installed.PdfTextTool) 'The default installation selected a kit extractor.'
Assert-Condition (!$installed.WorkspaceCommandLineExecutable) 'Default installation unexpectedly included the workspace CLI.'
$workspaceInput = Join-Path $release 'jueony-workspace.exe'
Write-TestPe $workspaceInput 3
$workspacePackage = & $packager @options -IncludeWorkspaceCommandLine -OutputDirectory (Join-Path $scratch 'workspace package')
$workspaceKit = & $kitBuilder -PackageDirectory $workspacePackage.Directory -ExpectedManifestSha256 $workspacePackage.ManifestSha256 -OutputDirectory (Join-Path $scratch 'workspace kit')
$workspaceRoot = (New-Item -Path (Join-Path $scratch 'workspace install') -ItemType Directory).FullName
$workspaceInstall = & $workspaceKit.Installer -PackageDirectory $workspaceKit.PackageDirectory -ExpectedManifestSha256 $workspaceKit.ManifestSha256 -InstallRoot $workspaceRoot
Assert-Condition ($workspaceInstall.CommandLineExecutable -and $workspaceInstall.WorkspaceCommandLineExecutable) 'The requested CLI paths were not both returned.'
Assert-Condition ((File-Hash $workspaceInstall.WorkspaceCommandLineExecutable) -ceq (File-Hash $workspaceInput)) 'Workspace CLI bytes changed during packaging or installation.'
$noticeName = 'NATIVE-GIX-NOTICES.md'
$installedNotice = Join-Path $workspaceInstall.Directory $noticeName
Assert-Condition ((File-Hash $installedNotice) -ceq (File-Hash (Join-Path $repo $noticeName))) 'Gitoxide notices changed during packaging or installation.'
[IO.File]::Delete($installedNotice)
Assert-Failure { & $packager -VerifyDirectory $workspaceInstall.Directory -ExpectedManifestSha256 $workspaceKit.ManifestSha256 } 'file inventory differs'
[IO.File]::Copy((Join-Path $repo $noticeName), $installedNotice)
'tampered' | Add-Content -LiteralPath $workspaceInstall.WorkspaceCommandLineExecutable
Assert-Failure { & $packager -VerifyDirectory $workspaceInstall.Directory -ExpectedManifestSha256 $workspaceKit.ManifestSha256 } 'jueony-workspace.exe'
Assert-Condition ($installed.ManifestSha256 -ceq $one.ManifestSha256) 'Kit installation changed the package digest.'
Assert-Failure { & $kitBuilder -PackageDirectory $first -ExpectedManifestSha256 $one.ManifestSha256 -OutputDirectory $kitPath } 'destination already exists'
Assert-Condition ((File-Hash (Join-Path $first 'rhwp-LICENSE.txt')) -ceq (File-Hash (Join-Path $engine 'LICENSE'))) 'License was not copied verbatim.'
Assert-Failure { & $packager @options -OutputDirectory $first } 'already exists'
Assert-Condition ((File-Hash (Join-Path $first 'package.json')) -ceq $one.ManifestSha256) 'Existing destination was changed.'
Assert-Failure { & $packager -VerifyDirectory $first -ExpectedManifestSha256 ('0' * 64) } 'differs from the expected digest'

$crateNotices = 'NATIVE-CRATE-NOTICES.md'
Assert-Condition ((File-Hash (Join-Path $first $crateNotices)) -ceq (File-Hash (Join-Path $repo $crateNotices))) 'Crate notices were not copied verbatim.'
$unnoticed = Join-Path $scratch 'unnoticed crate'
Copy-Item -LiteralPath $first -Destination $unnoticed -Recurse
$unnoticedFile = Join-Path $unnoticed $crateNotices
$droppedRow = (Get-Content -LiteralPath $unnoticedFile | Where-Object { $_ -like '| windows-sys-*' } | Select-Object -First 1)
Assert-Condition ([bool]$droppedRow) 'The crate notices have no windows-sys row to remove.'
$kept = ((Get-Content -LiteralPath $unnoticedFile) | Where-Object { $_ -cne $droppedRow }) -join "`n"
[IO.File]::WriteAllText($unnoticedFile, $kept, [Text.UTF8Encoding]::new($false))
$unnoticedManifestPath = Join-Path $unnoticed 'package.json'
$unnoticedManifest = Get-Content -LiteralPath $unnoticedManifestPath -Raw | ConvertFrom-Json -AsHashtable
$record = $unnoticedManifest.files | Where-Object { $_.path -ceq $crateNotices }
$record.bytes = (Get-Item -LiteralPath $unnoticedFile).Length
$record.sha256 = File-Hash $unnoticedFile
$unnoticedManifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $unnoticedManifestPath -Encoding utf8NoBOM
Assert-Failure { & $packager -VerifyDirectory $unnoticed } 'Crate notice missing for locked package: windows-sys-'

$injected = Join-Path $first 'extra-file.dll'
'Unexpected file' | Set-Content -LiteralPath $injected
Assert-Failure { & $packager -VerifyDirectory $first } 'file inventory differs'
[IO.File]::Delete($injected)
$manifest = Join-Path $first 'package.json'
$correctManifest = [IO.File]::ReadAllBytes($manifest)
$invalidManifest = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json -AsHashtable
$invalidManifest.files[0].path = '../outside.exe'
$invalidManifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifest
Assert-Failure { & $packager -VerifyDirectory $first } 'Invalid file record'
[IO.File]::WriteAllBytes($manifest, $correctManifest)
$null = & $packager -VerifyDirectory $first -ExpectedManifestSha256 $one.ManifestSha256
$changed = Join-Path $second 'jueony-doc.exe'
$bytes = [IO.File]::ReadAllBytes($changed)
$bytes[$bytes.Length - 1] = 1
[IO.File]::WriteAllBytes($changed, $bytes)
Assert-Failure { & $packager -VerifyDirectory $second } 'Package file differs from the manifest: jueony-doc.exe'

$withoutCli = Join-Path $scratch 'editor only'
$options.IncludeCommandLine = $false
$null = & $packager @options -OutputDirectory $withoutCli
Assert-Condition (!(Test-Path -LiteralPath (Join-Path $withoutCli 'jueony-doc.exe'))) 'An unrequested CLI was included.'
$null = & $packager -VerifyDirectory $withoutCli

$mismatchPath = Join-Path $scratch 'dev build.json'
$receipt.profile = 'dev'
$receipt | ConvertTo-Json | Set-Content -LiteralPath $mismatchPath
$options.BuildEvidence = $mismatchPath
$badReceipt = Join-Path $scratch 'bad receipt output'
Assert-Failure { & $packager @options -OutputDirectory $badReceipt } 'release evidence does not match'
Assert-Condition (!(Test-Path -LiteralPath $badReceipt)) 'A failed receipt created an output directory.'

$wrongPinPath = Join-Path $scratch 'wrong hash build.json'
$receipt.profile = 'release'
$receipt.sourceManifestSha256 = '0' * 64
$receipt | ConvertTo-Json | Set-Content -LiteralPath $wrongPinPath
$options.BuildEvidence = $wrongPinPath
$badPin = Join-Path $scratch 'bad pin output'
Assert-Failure { & $packager @options -OutputDirectory $badPin } 'release evidence does not match'
Assert-Condition (!(Test-Path -LiteralPath $badPin)) 'A pin mismatch created an output directory.'

$options.BuildEvidence = $receiptPath
$stubs = Join-Path $scratch 'wrong architecture'
New-Item -Path $stubs -ItemType Directory | Out-Null
$wrongMachinePe = Join-Path $stubs 'jueony-editor-native.exe'
Write-TestPe $wrongMachinePe 2 0x014c
(Get-Item -LiteralPath $wrongMachinePe).IsReadOnly = $true
$options.ReleaseDirectory = $stubs
$badPe = Join-Path $scratch 'bad PE output'
Assert-Failure { & $packager @options -OutputDirectory $badPe } 'Expected a Windows AMD64 executable'
Assert-Condition (!(Test-Path -LiteralPath $badPe)) 'A failed executable check created an output directory.'
Assert-Condition (@(Get-ChildItem -LiteralPath $scratch -Force -Filter '.jueony-native-*').Count -eq 0) 'A failed package left staging data.'
Assert-Condition ((Get-Item -LiteralPath $wrongMachinePe).IsReadOnly) 'Staging cleanup changed source attributes.'
foreach ($sourcePath in $sourceHashes.Keys) {
    Assert-Condition ((File-Hash $sourcePath) -ceq $sourceHashes[$sourcePath]) "Source changed: $sourcePath"
}

[pscustomobject]@{ Result = 'PASS'; ScratchDirectory = $scratch; ManifestSha256 = $one.ManifestSha256 }
