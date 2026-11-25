#requires -Version 7.0
param([Parameter(Mandatory)][string]$ScratchDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$helper = Join-Path $root 'scripts/test-native-editor-portable-install.ps1'
$ast = [scriptblock]::Create((Get-Content -LiteralPath $helper -Raw)).Ast
$node = $ast.Find({ param($item) $item -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
    $item.Name -ceq 'Get-EffectiveLocalAppData' },$true)
. ([scriptblock]::Create($node.Extent.Text))
$known = Get-EffectiveLocalAppData
if ($known -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $known 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }

$probe = Join-Path $root 'scripts/Test-NativeInstalledRecordingProfile.ps1'
$ast = [scriptblock]::Create((Get-Content -LiteralPath $probe -Raw)).Ast
$native = $ast.Find({ param($item) $item -is [System.Management.Automation.Language.CommandAst] -and
    $item.GetCommandName() -eq 'Add-Type' },$true)
& ([scriptblock]::Create($native.Extent.Text))
$publish = $ast.Find({ param($item) $item -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
    $item.Name -ceq 'Test-Publication' },$true)
. ([scriptblock]::Create($publish.Extent.Text))

$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$workspace = (New-Item -ItemType Directory -Path (Join-Path $scratch 'workspace-control')).FullName
$view = (New-Item -ItemType Directory -Path (Join-Path $known 'Jueony/ViewPreferences') -Force).FullName

try {
    [ordered]@{
        workspaceDirectory = $workspace
        viewPreferencesDirectory = $view
        workspaceControl = Test-Publication $workspace
        disposableProductPath = Test-Publication $view
    } | ConvertTo-Json -Depth 5 | Tee-Object (Join-Path $scratch 'result.json')
} finally {
    foreach ($name in 'stage.tmp','record.json','record.lock') {
        [IO.File]::Delete((Join-Path $view $name))
    }
    [IO.Directory]::Delete($view, $false)
    [IO.Directory]::Delete((Split-Path -Parent $view), $false)
}
