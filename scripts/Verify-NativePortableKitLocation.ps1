#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$KitRecord,
    [Parameter(Mandatory)][string]$OtherKitRecord,
    [Parameter(Mandatory)][string]$HelperScript,
    [Parameter(Mandatory)][string]$FixtureStem,
    [Parameter(Mandatory)][string]$ScratchDirectory
)
$ErrorActionPreference = 'Stop'
$ast = [scriptblock]::Create((Get-Content -LiteralPath $HelperScript -Raw)).Ast
foreach ($name in 'Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Assert-InstalledGui','Assert-InstalledCli') {
    $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name}, $true)
    if (!$node) { throw "Missing helper $name." }
    . ([scriptblock]::Create($node.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}

function Assert-KitHashes($Kit, [string]$Directory) {
    foreach ($file in $Kit.sha256.Keys) {
        $hash = (Get-FileHash -LiteralPath (Join-Path $Directory $file)).Hash
        if ($hash -ine $Kit.sha256[$file]) { throw "Kit hash mismatch: $file" }
        Write-Host "$($Kit.product) $file $hash $Directory"
    }
}
function Read-Kit([string]$Record) {
    $kit = Get-Content -LiteralPath $Record -Raw | ConvertFrom-Json -AsHashtable
    if ($kit.engineSha256) { $kit.sha256['engine-source.json'] = $kit.engineSha256 }
    $kit.Package = Join-Path $kit.kit 'package'
    $kit.Digest = $kit.sha256['package.json']
    $kit.Installer = Join-Path $kit.kit 'Install-NativeEditorPortable.ps1'
    Assert-KitHashes $kit $kit.Package
    return $kit
}

$kit = Read-Kit $KitRecord
$other = Read-Kit $OtherKitRecord
if ($kit.Digest -ieq $other.Digest) { throw 'Distinct payloads are required for the cross-kit collision.' }
if (Test-Path -LiteralPath $ScratchDirectory) { throw 'Choose a new scratch directory.' }
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$root = (New-Item -ItemType Directory -Path (Join-Path $scratch 'Portable installation')).FullName
$install = & $kit.Installer -PackageDirectory $kit.Package -ExpectedManifestSha256 $kit.Digest -InstallRoot $root
$snapshot = @(Get-ChildItem -LiteralPath $install.Directory -Force -File | Get-FileHash)
foreach ($candidate in $kit,$other) {
    $rejection = $null
    try { $null = & $candidate.Installer -PackageDirectory $candidate.Package -ExpectedManifestSha256 $candidate.Digest -InstallRoot $root }
    catch { $rejection = $_.Exception.Message }
    if ($rejection -cne "Installation destination already exists: $($install.Directory)") {
        throw "Unexpected collision result for $($candidate.product): $rejection"
    }
    Write-Host "Collision rejected $($candidate.product): $rejection"
}
$after = @(Get-ChildItem -LiteralPath $install.Directory -Force -File | Get-FileHash)
if ((Compare-Object $snapshot $after -Property Path,Hash) -or @(Get-ChildItem -LiteralPath $root -Force).Count -ne 1) {
    throw 'A rejected installation changed the destination or left staging content.'
}
Assert-KitHashes $kit $install.Directory

$associationScript = Join-Path $kit.kit 'New-NativeEditorAssociation.ps1'
$association = & $associationScript -PackageDirectory $install.Directory -ExpectedManifestSha256 $kit.Digest -OutputDirectory (Join-Path $scratch 'Review association')
$register = Get-Content -LiteralPath $association.RegisterFile
$remove = Get-Content -LiteralPath $association.RemoveFile
$classes = 'HKEY_CURRENT_USER\Software\Classes'
$id = 'Jueony.NativeEditor.Document.1'
$expected = '"{0}" "%1"' -f $install.EditorExecutable
$escaped = $expected.Replace('\','\\').Replace('"','\"')
$verbIndex = [Array]::IndexOf($register,"[$classes\$id\shell\open\command]")
if ($verbIndex -lt 0 -or $register[$verbIndex + 1] -cne ('@="{0}"' -f $escaped) -or
    $remove -cnotcontains "[-$classes\$id]" -or (($register + $remove) -match 'UserChoice')) {
    throw 'The reviewed Shell verb or removal did not match the selected installation.'
}
foreach ($extension in '.hwp','.hwpx') {
    $section = "[$classes\$extension\OpenWithProgids]"
    $registerIndex = [Array]::IndexOf($register,$section)
    $removeIndex = [Array]::IndexOf($remove,$section)
    if ($registerIndex -lt 0 -or $removeIndex -lt 0 -or
        $register[$registerIndex + 1] -cne ('"{0}"=""' -f $id) -or $remove[$removeIndex + 1] -cne ('"{0}"=-' -f $id)) {
        throw "Unexpected Open With registration or removal for $extension."
    }
}
Write-Host "Reviewed both extensions -> $expected"
Get-FileHash -LiteralPath $association.RegisterFile,$association.RemoveFile | Format-List Hash,Path

$docs = foreach ($extension in 'hwp','hwpx') {
    $copy = Join-Path $scratch "Synthetic document.$extension"
    [IO.File]::Copy([IO.Path]::GetFullPath("$FixtureStem.$extension"), $copy)
    $copy
}
$original = Get-FileHash -LiteralPath $docs
Assert-InstalledCli $install $docs $scratch
foreach ($doc in $docs) {
    Assert-InstalledGui $install $doc $scratch
    Write-Host "Installed GUI opened and exited 0: $doc"
}
if (Compare-Object $original (Get-FileHash -LiteralPath $docs) -Property Path,Hash) { throw 'Synthetic documents changed.' }
Write-Host 'PASS: same-version overwrite blocked, both files inspected and opened, association files generated only.'
