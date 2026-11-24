#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceScripts,
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][string]$ManifestSha256,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string[]]$Documents,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [switch]$IntegritySchema
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$helper = Join-Path $SourceScripts 'test-native-editor-portable-install.ps1'
$ast = [scriptblock]::Create((Get-Content -LiteralPath $helper -Raw)).Ast
foreach ($name in 'Get-EffectiveLocalAppData', 'Initialize-TestMenu', 'Start-TestProcess', 'Stop-TestProcess',
    'Wait-EditorWindow', 'Save-TestDocument', 'Assert-InstalledCli', 'Assert-InstalledGui') {
    $node = $ast.Find({
        param($candidate)
        $candidate -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $candidate.Name -ceq $name
    }, $true)
    if (!$node) { throw "Portable test helper is missing $name." }
    . ([scriptblock]::Create($node.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$stage = (New-Item -ItemType Directory -Path (Join-Path $scratch 'install')).FullName
$neighbor = Join-Path $stage 'keep.txt'
'Synthetic adjacent file' | Set-Content -LiteralPath $neighbor
$neighborHash = (Get-FileHash -LiteralPath $neighbor).Hash
$installer = Join-Path $SourceScripts 'Install-NativeEditorPortable.ps1'
$verifier = Join-Path $SourceScripts 'Package-NativeEditor.ps1'
$install = & $installer -PackageDirectory $PackageDirectory -ExpectedManifestSha256 $ManifestSha256 -InstallRoot $stage
if ((Get-FileHash -LiteralPath $install.EditorExecutable).Hash -ne $EditorSha256) { throw 'Installed editor SHA differs.' }
$hashes = @(Get-FileHash -LiteralPath $Documents)
$recovery = (New-Item -ItemType Directory -Path (Join-Path $profile 'Jueony/NativeRecovery') -Force).FullName
Initialize-TestMenu
$published = foreach ($original in $hashes) {
    $ext = [IO.Path]::GetExtension($original.Path)
    $tag = switch ($ext) { '.hwp' { 1 }; '.hwpx' { 2 }; default { throw "Unexpected format $ext." } }
    $payload = [IO.File]::ReadAllBytes($original.Path)
    $source = Assert-InstalledCli $install @($original.Path) $scratch -Report
    $legacySaveHash = $null
    $schemas = if ($IntegritySchema) { 1, 2, 3 } else { 1, 2 }
    foreach ($schema in $schemas) {
        $key = '0123456789ABCDEFGHIJKLMN'
        $draft = Join-Path $recovery "draft-$key.snapshot"
        if (Test-Path -LiteralPath $draft) { throw 'A snapshot already exists at the test key.' }
        $header = [byte[]]::new(60)
        [Text.Encoding]::ASCII.GetBytes('JUEONYRC').CopyTo($header, 0)
        $header[8] = $schema
        $header[10] = $tag
        [Text.Encoding]::ASCII.GetBytes($key).CopyTo($header, 12)
        [BitConverter]::GetBytes([uint64]1).CopyTo($header, 36)
        [BitConverter]::GetBytes([uint64]7).CopyTo($header, 44)
        [BitConverter]::GetBytes([uint64]$payload.Length).CopyTo($header, 52)
        # Schema 2 binds text-box metadata to the envelope. An unrelated selection must fall back safely.
        $metadata = [byte[]]::new(0)
        if ($schema -eq 2) {
            $metadata = [byte[]]::new(52)
            [Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes('unrelated synthetic text box')).CopyTo($metadata, 20)
        }
        if ($schema -eq 3) {
            $header[11] = 2
            $name = [Text.Encoding]::UTF8.GetBytes("합성 G101 $ext")
            $prefix = [byte[]]::new(19)
            $prefix[8] = 1
            [BitConverter]::GetBytes([uint64]1795564800000).CopyTo($prefix, 9)
            [BitConverter]::GetBytes([uint16]$name.Length).CopyTo($prefix, 17)
            $metadata = [byte[]]($prefix + $name)
        }
        $digest = [Security.Cryptography.SHA256]::HashData([byte[]]($header + $payload + $metadata))
        $envelope = [byte[]]($header + $digest + $payload + $metadata)
        if ($schema -eq 3) {
            $damaged = [byte[]]$envelope.Clone()
            $damaged[$damaged.Length - 1] = $damaged[$damaged.Length - 1] -bxor 1
            [IO.File]::WriteAllBytes($draft, $damaged)
            $damagedHash = (Get-FileHash -LiteralPath $draft).Hash
            $editor = Start-TestProcess $install.EditorExecutable @() $scratch
            try {
                $owner = Wait-EditorWindow $editor 'Jueony'
                if ([JueonyPortableQa.Menu]::FindWindow($editor.Id, 'Jueony 자동 복구') -ne [IntPtr]::Zero) {
                    throw "Tampered $ext snapshot was offered for restoration."
                }
                $deadline = [DateTime]::UtcNow.AddSeconds(10)
                do {
                    $editor.Refresh()
                    if ($editor.MainWindowHandle -eq $owner -and $editor.CloseMainWindow()) { break }
                    if ([DateTime]::UtcNow -ge $deadline) { throw "Main window for tampered $ext was not ready to close." }
                    Start-Sleep -Milliseconds 100
                } while (!$editor.HasExited)
                if (!$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
                    throw "Editor with a tampered $ext snapshot did not close normally."
                }
            } finally { Stop-TestProcess $editor; $editor.Dispose() }
            $damageEvidence = Join-Path $scratch "schema-3-$tag-tampered.snapshot"
            [IO.File]::Copy($draft, $damageEvidence)
            if ((Get-FileHash -LiteralPath $damageEvidence).Hash -ne $damagedHash) { throw 'Tampered snapshot changed.' }
            [IO.File]::Delete($draft)
            Write-Host "PASS schema 3 $ext with modified display name was excluded and preserved. SHA-256 $damagedHash."
            Get-FileHash -LiteralPath $damageEvidence
        }
        [IO.File]::WriteAllBytes($draft, $envelope)
        $draftHash = (Get-FileHash -LiteralPath $draft).Hash
        $saved = Join-Path $scratch "schema-$schema$ext"
        $editor = Start-TestProcess $install.EditorExecutable @() $scratch
        try {
            $prompt = Wait-EditorWindow $editor 'Jueony 자동 복구'
            $owner = [JueonyPortableQa.Menu]::Owner($prompt)
            if ($owner -eq [IntPtr]::Zero) { throw 'Recovery prompt has no owner.' }
            [JueonyPortableQa.Menu]::Command($prompt, 6)
            $deadline = [DateTime]::UtcNow.AddSeconds(10)
            while ([JueonyPortableQa.Menu]::FindWindow($editor.Id, 'Jueony 자동 복구') -ne [IntPtr]::Zero) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Recovery prompt did not close.' }
                Start-Sleep -Milliseconds 100
            }
            Save-TestDocument $owner $editor $saved
            if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
                throw 'The recovered editor did not close normally.'
            }
        } finally { Stop-TestProcess $editor; $editor.Dispose() }
        $restored = Assert-InstalledCli $install @($saved) $scratch -Report
        if (($source | ConvertTo-Json -Depth 10 -Compress) -cne ($restored | ConvertTo-Json -Depth 10 -Compress)) {
            throw "Schema $schema $ext recovery changed the CLI inspection result."
        }
        if ($IntegritySchema) {
            $savedHash = (Get-FileHash -LiteralPath $saved).Hash
            if ($schema -eq 1) { $legacySaveHash = $savedHash }
            if ($savedHash -ne $legacySaveHash) { throw "Schema $schema $ext saved bytes differ from the legacy recovery." }
        }
        $archived = Join-Path $scratch "schema-$schema-$tag.snapshot"
        [IO.File]::Copy($draft, $archived)
        if ((Get-FileHash -LiteralPath $archived).Hash -ne $draftHash) { throw 'Recovery snapshot bytes changed.' }
        [IO.File]::Delete($draft)
        if (Test-Path -LiteralPath $draft) { throw 'The synthetic snapshot was not removed from the disposable profile.' }
        Assert-InstalledGui $install $saved $scratch
        Write-Host "PASS schema $schema $ext restored, saved and reopened. Snapshot SHA-256 $draftHash."
        Get-FileHash -LiteralPath @($saved, $archived)
    }
}

# Portable removal is scoped to this verified test payload. Adjacent data stays in place.
$verified = & $verifier -VerifyDirectory $install.Directory -ExpectedManifestSha256 $ManifestSha256
$installed = (Get-Item -LiteralPath $verified.Directory).FullName
if ((Split-Path -Parent $installed) -cne $stage) { throw 'Install directory is outside the test stage.' }
foreach ($entry in Get-ChildItem -LiteralPath $installed -Force) {
    if ($entry.PSIsContainer -or $entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'Unexpected non-file entry in the verified portable payload.'
    }
    [IO.File]::Delete($entry.FullName)
}
[IO.Directory]::Delete($installed, $false)
if ((Get-FileHash -LiteralPath $neighbor).Hash -ne $neighborHash -or (Test-Path -LiteralPath $installed) -or
    (Compare-Object @($hashes) @(Get-FileHash -LiteralPath $hashes.Path) -Property Path,Hash) -or
    (Compare-Object @($published) @(Get-FileHash -LiteralPath $published.Path) -Property Path,Hash)) {
    throw 'Portable removal altered adjacent files, sources, or outputs.'
}
$null = & $verifier -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ManifestSha256
'PASS removed only the disposable installed payload. Neighbor, original inputs, saved copies, snapshots and source package preserved.'
