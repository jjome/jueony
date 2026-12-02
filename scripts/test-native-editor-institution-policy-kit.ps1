#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$PolicyFixture,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [string]$HwpFixture,
    [string]$HwpxFixture,
    [switch]$GuiSmoke,
    [switch]$HardLinkProbe
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ([bool]$HwpFixture -ne [bool]$HwpxFixture -or ($GuiSmoke -and !$HwpFixture)) {
    throw 'Supply both document fixtures for the CLI or GUI smoke test.'
}
if (Test-Path -LiteralPath $ScratchDirectory) { throw 'Use a new scratch directory.' }
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$fixture = (Resolve-Path -LiteralPath $PolicyFixture).Path
$fixtureHash = (Get-FileHash -LiteralPath $fixture).Hash
$kit = & (Join-Path $PSScriptRoot 'New-NativeEditorOfflineKit.ps1') -PackageDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256 -OutputDirectory (Join-Path $scratch 'kit')
$audit = Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1'
$declaration = Join-Path $scratch 'declaration.json'
$installRoot = (New-Item (Join-Path $scratch 'install') -ItemType Directory).FullName
$contract = @{
    schema=1
    manifests=@{package=$kit.ManifestSha256;poppler=$null}
    assets=@(Get-ChildItem -LiteralPath $kit.Directory -File | ForEach-Object {
        @{path=$_.Name;sha256=(Get-FileHash -LiteralPath $_.FullName).Hash}
    })
    notices=@('package/THIRD_PARTY_NOTICES.md')
    runtimePaths=@{editor='package/jueony-editor-native.exe'}
    externalUrls=@()
}
function Save-Declaration {
    $contract | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $declaration -Encoding utf8NoBOM
    (Get-FileHash -LiteralPath $declaration).Hash
}
function Invoke-Audit([string]$Digest) {
    & $audit -KitDirectory $kit.Directory -Declaration $declaration -ExpectedDeclarationSha256 $Digest
}
function Assert-Rejected([string]$Digest,[string]$Expected) {
    try { $null = Invoke-Audit $Digest }
    catch {
        if (!$_.Exception.Message.Contains($Expected)) { throw }
        if (@(Get-ChildItem -LiteralPath $installRoot -Force).Count) { throw 'Preflight published an installation.' }
        "PASS rejected $Expected before installation."
        return
    }
    throw "Expected rejection: $Expected"
}

if ($null -ne (Invoke-Audit (Save-Declaration)).InstitutionPolicyPath) { throw 'Default kit unexpectedly produced a policy path.' }
'PASS default kit without a policy file.'
$folder = (New-Item (Join-Path $kit.Directory 'institution') -ItemType Directory).FullName
$path = Join-Path $folder 'policy.json'
[IO.File]::Copy($fixture,$path)
$policyRecord = @{path='institution/policy.json';sha256=$fixtureHash}
$contract.assets += $policyRecord
$contract.runtimePaths.institutionPolicy='institution/policy.json'
$contract.externalUrls=@(@{url='https://api.openai.com/v1/responses';kind='service'})
$approved = Save-Declaration
if ((Invoke-Audit $approved).InstitutionPolicyPath -cne $path) { throw 'Missing verified absolute policy path.' }
if ($HardLinkProbe) {
    $outside = Join-Path $scratch 'outside-policy.json'
    Move-Item -LiteralPath $path -Destination $outside
    $null = New-Item -ItemType HardLink -Path $path -Target $outside
    Assert-Rejected $approved 'Hard-linked managed policy'
    if ((Get-FileHash -LiteralPath $outside).Hash -cne $fixtureHash) { throw 'The outside policy changed.' }
    [IO.File]::Delete($path)
    Move-Item -LiteralPath $outside -Destination $path
}
Add-Content -LiteralPath $path -Value 'tampered'
Assert-Rejected $approved 'Institution asset SHA-256 mismatch'
[IO.File]::Delete($path)
Assert-Rejected $approved 'Required institution asset is missing'
[IO.File]::Copy($fixture,$path)

$bad = Get-Content -LiteralPath $fixture -Raw | ConvertFrom-Json -AsHashtable
$bad.rules[0].destination = 'https://api.openai.com/v1/other'
$bad | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $path -Encoding utf8NoBOM
$policyRecord.sha256 = (Get-FileHash -LiteralPath $path).Hash
Assert-Rejected (Save-Declaration) 'Managed policy destination is not a declared service URL'
[IO.File]::Copy($fixture,$path,$true)
$policyRecord.sha256 = $fixtureHash
$null = Invoke-Audit (Save-Declaration)

$callerPath = $env:JUEONY_INSTITUTION_POLICY
$callerHash = $env:JUEONY_INSTITUTION_POLICY_SHA256
$callerTool = $env:JUEONY_PDFTOTEXT
$install = & $kit.Installer -PackageDirectory $kit.PackageDirectory -ExpectedManifestSha256 $kit.ManifestSha256 `
    -InstallRoot $installRoot -InstitutionPolicyPath $path -ExpectedInstitutionPolicySha256 $fixtureHash
if ($null -ne $install.EditorProcessId -or $env:JUEONY_INSTITUTION_POLICY -cne $callerPath -or
    $env:JUEONY_INSTITUTION_POLICY_SHA256 -cne $callerHash) { throw 'Install-only changed the calling process.' }

# Reuse the editor launch boundary with a quiet child to check managed and inherited settings.
$installerAst = [scriptblock]::Create((Get-Content -LiteralPath $kit.Installer -Raw)).Ast
$launcher = $installerAst.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
    $node.Name -ceq 'Start-InstalledEditorProcess' }, $true)
. ([scriptblock]::Create($launcher.Extent.Text))
foreach ($mode in 'managed-with-tool', 'managed-without-tool', 'portable') {
    $managed = $mode -cne 'portable'
    $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $PSHOME 'pwsh.exe'))
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $scratch
    $start.Environment['JUEONY_INSTITUTION_POLICY'] = 'synthetic-caller-path'
    $start.Environment['JUEONY_INSTITUTION_POLICY_SHA256'] = 'a' * 64
    $start.Environment['JUEONY_PDFTOTEXT'] = 'synthetic-caller-extractor'
    $pdfTextTool = if ($mode -ceq 'managed-with-tool') { Join-Path $scratch 'bundled extractor/pdftotext.exe' }
    $start.Environment['JUEONY_TEST_EXPECTED_TOOL'] = if ($pdfTextTool) { $pdfTextTool } else { 'synthetic-caller-extractor' }
    $policy = if ($managed) { $install.InstitutionPolicy }
    $start.Environment['JUEONY_TEST_EXPECTED_PATH'] = if ($managed) { $path } else { 'synthetic-caller-path' }
    $start.Environment['JUEONY_TEST_EXPECTED_HASH'] = if ($managed) { $fixtureHash.ToLowerInvariant() } else { 'a' * 64 }
    foreach ($argument in '-NoProfile', '-NonInteractive', '-Command',
        'if ($env:JUEONY_INSTITUTION_POLICY -cne $env:JUEONY_TEST_EXPECTED_PATH -or $env:JUEONY_INSTITUTION_POLICY_SHA256 -cne $env:JUEONY_TEST_EXPECTED_HASH -or $env:JUEONY_PDFTOTEXT -cne $env:JUEONY_TEST_EXPECTED_TOOL) { exit 1 }; exit 0') {
        $start.ArgumentList.Add($argument)
    }
    $child = Start-InstalledEditorProcess $start $policy $pdfTextTool
    try {
        if (!$child.WaitForExit(15000)) { $child.Kill(); $child.WaitForExit(); throw 'Policy child timed out.' }
        if ($child.ExitCode -ne 0) { throw "Child launch settings did not match ($mode)." }
    } finally { $child.Dispose() }
}
if ($env:JUEONY_INSTITUTION_POLICY -cne $callerPath -or $env:JUEONY_INSTITUTION_POLICY_SHA256 -cne $callerHash -or
    $env:JUEONY_PDFTOTEXT -cne $callerTool) {
    throw 'Starting a child changed the calling process settings.'
}
'PASS managed launches select the bundled PDF extractor when present and ordinary launches inherit the caller settings.'
if ((Get-FileHash -LiteralPath $path).Hash -cne $fixtureHash -or (Get-FileHash -LiteralPath $fixture).Hash -cne $fixtureHash -or
    (Test-Path -LiteralPath (Join-Path $install.Directory 'institution'))) { throw 'Portable installation changed the policy or copied it into the app payload.' }
$null = Invoke-Audit (Save-Declaration)
"PASS installed $($install.Version) with the kit-side policy preserved at $path (SHA-256 $fixtureHash)."

if ($HwpFixture) {
    $helper = Join-Path $PSScriptRoot 'test-native-editor-portable-install.ps1'
    $ast = [scriptblock]::Create((Get-Content -LiteralPath $helper -Raw)).Ast
    foreach ($name in 'Start-TestProcess','Stop-TestProcess','Assert-InstalledCli','Assert-InstalledGui','Get-EffectiveLocalAppData') {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        . ([scriptblock]::Create($node.Extent.Text))
    }
    $originals = @(Get-FileHash -LiteralPath @((Resolve-Path -LiteralPath $HwpFixture).Path,(Resolve-Path -LiteralPath $HwpxFixture).Path))
    $documents = foreach ($original in $originals) {
        $copy = Join-Path $scratch ([IO.Path]::GetFileName($original.Path))
        [IO.File]::Copy($original.Path,$copy)
        Get-FileHash -LiteralPath $copy
    }
    Assert-InstalledCli $install $documents.Path $scratch
    if ($GuiSmoke) {
        $profile = Get-EffectiveLocalAppData
        if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
            (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
            throw 'GUI smoke requires an empty disposable Known Folder and no inherited institution policy setting.'
        }
        foreach ($doc in $documents) {
            Assert-InstalledGui $install $doc.Path $scratch
            "PASS installed GUI opened and closed $([IO.Path]::GetExtension($doc.Path)) in the disposable Known Folder."
        }
    }
    foreach ($protected in @($originals) + @($documents)) {
        if ((Get-FileHash -LiteralPath $protected.Path).Hash -cne $protected.Hash) { throw "Synthetic document changed: $($protected.Path)" }
    }
    'PASS original synthetic inputs and temporary document copies preserved.'
}
$sourceNotices = @(Get-ChildItem -LiteralPath $PackageDirectory -File | Where-Object Name -match 'LICENSE|NOTICE|COPYRIGHT')
foreach ($notice in $sourceNotices) {
    $before = (Get-FileHash -LiteralPath $notice.FullName).Hash
    foreach ($directory in $kit.PackageDirectory,$install.Directory) {
        if ((Get-FileHash -LiteralPath (Join-Path $directory $notice.Name)).Hash -cne $before) {
            throw "Notice bytes changed: $($notice.Name)"
        }
    }
}
if ((Get-FileHash -LiteralPath $path).Hash -cne $fixtureHash) { throw 'Policy changed after install verification.' }
$null = & (Join-Path $PSScriptRoot 'Package-NativeEditor.ps1') -VerifyDirectory $install.Directory -ExpectedManifestSha256 $kit.ManifestSha256
"PASS $($sourceNotices.Count) source notices and the installed package inventory verified."
