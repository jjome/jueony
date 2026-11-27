#requires -Version 7.0
[CmdletBinding()]
param([string]$DisposableProfileRoot)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$failures = [Collections.Generic.List[string]]::new()

# Load only the two definitions. Running the portable regression would install and launch the kit.
try {
    $source = Join-Path $PSScriptRoot 'test-native-editor-portable-install.ps1'
    $tokens = $null
    $parseErrors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile($source, [ref]$tokens, [ref]$parseErrors)
    if ($parseErrors.Count) { throw 'Invalid portable regression source.' }
    foreach ($name in 'Get-EffectiveLocalAppData', 'Get-LocalExistingItem') {
        $definition = $ast.Find({ param($node)
            $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name
        }, $true)
        if (!$definition) { throw 'Missing portable regression helper.' }
        . ([scriptblock]::Create($definition.Extent.Text))
    }
    if (!$IsWindows) { throw 'Windows is required.' }
    $knownProfile = Get-EffectiveLocalAppData
    if (!$knownProfile) { throw 'Known Folder lookup returned no path.' }
    $knownProfile = (Get-LocalExistingItem $knownProfile -Directory).FullName
} catch {
    $knownProfile = $null
    $failures.Add('KNOWN_FOLDER_UNAVAILABLE_OR_UNSAFE')
}

if ($knownProfile) {
    try {
        if ($DisposableProfileRoot) {
            $root = (Get-LocalExistingItem $DisposableProfileRoot -Directory).FullName
            $prefix = $root.TrimEnd('\') + '\'
            $disposable = $knownProfile.Equals($root, [StringComparison]::OrdinalIgnoreCase) -or
                $knownProfile.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
        } else {
            # Match the existing installed-kit GUI gate when no explicit root was supplied.
            $disposable = $knownProfile -match '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$'
        }
        if (!$disposable) { $failures.Add('KNOWN_FOLDER_OUTSIDE_DISPOSABLE_ROOT') }
    } catch {
        $failures.Add('DISPOSABLE_ROOT_UNAVAILABLE_OR_UNSAFE')
    }

    try {
        $null = Get-Item -LiteralPath (Join-Path $knownProfile 'Jueony') -Force
        $failures.Add('JUEONY_PROFILE_EXISTS')
    } catch [System.Management.Automation.ItemNotFoundException] {
        # Absence is the expected state.
    } catch {
        $failures.Add('JUEONY_PROFILE_ABSENCE_UNVERIFIED')
    }
}

if (Test-Path Env:JUEONY_INSTITUTION_POLICY) {
    $failures.Add('INSTITUTION_POLICY_INHERITED')
}

if ($failures.Count) {
    $failures
    exit 1
}
exit 0
