#requires -Version 5.1
<#
.SYNOPSIS
Selects the verification targets that a set of changed paths requires.

.DESCRIPTION
Reads scripts/native-verification/change-impact-map.json. Each changed path is matched against the rule
globs ('**' crosses directories, '*' and '?' stay inside one path segment, matching is case-sensitive on
forward-slash paths). A source path that no rule matches selects the fallback targets. Documentation-only
changes select nothing. The script reads Git metadata and the map; it runs no test.

Runs in Windows PowerShell 5.1 and PowerShell 7. A script target's command names the host its
'#requires -Version' line needs: 'pwsh' for 6 or later, otherwise Windows PowerShell.
#>
[CmdletBinding(DefaultParameterSetName = 'Diff')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Diff')][string]$BaseRef,
    [Parameter(ParameterSetName = 'Diff')][string]$HeadRef = 'HEAD',
    [Parameter(ParameterSetName = 'Diff')][switch]$IncludeWorkingTree,
    [Parameter(Mandatory, ParameterSetName = 'Paths')][string[]]$ChangedPath,
    [Parameter(Mandatory, ParameterSetName = 'All')][switch]$All,
    [string]$MapPath,
    [string]$OutputPath,
    [ValidateSet('wrapper', 'app', 'package', 'hancom')][string[]]$Layer,
    [string]$RepositoryRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$RepositoryRoot) { $RepositoryRoot = Split-Path -Parent $PSScriptRoot }
$repo = (Resolve-Path -LiteralPath $RepositoryRoot).ProviderPath
if (!$MapPath) { $MapPath = Join-Path $PSScriptRoot 'native-verification/change-impact-map.json' }
$MapPath = (Resolve-Path -LiteralPath $MapPath).ProviderPath

function ConvertTo-PlainData($Value) {
    # ConvertFrom-Json in Windows PowerShell 5.1 has no -AsHashtable: objects become ordered dictionaries
    # and arrays stay arrays, so the map reads the same way in both hosts.
    if ($null -eq $Value) { return $null }
    if ($Value -is [System.Management.Automation.PSCustomObject]) {
        $table = [ordered]@{}
        foreach ($property in $Value.PSObject.Properties) { $table[$property.Name] = ConvertTo-PlainData $property.Value }
        return $table
    }
    if ($Value -is [Collections.IList]) {
        $items = [object[]]@(foreach ($item in $Value) { , (ConvertTo-PlainData $item) })
        return , $items
    }
    return $Value
}

function ConvertTo-GlobRegex([string]$Glob) {
    $pattern = New-Object Text.StringBuilder '\A'
    $index = 0
    while ($index -lt $Glob.Length) {
        $character = $Glob[$index]
        if ($character -eq '*') {
            if ($index + 1 -lt $Glob.Length -and $Glob[$index + 1] -eq '*') {
                if ($index + 2 -lt $Glob.Length -and $Glob[$index + 2] -eq '/') {
                    $null = $pattern.Append('(?:[^/]+/)*')
                    $index += 3
                } else {
                    $null = $pattern.Append('.*')
                    $index += 2
                }
                continue
            }
            $null = $pattern.Append('[^/]*')
        } elseif ($character -eq '?') {
            $null = $pattern.Append('[^/]')
        } else {
            $null = $pattern.Append([regex]::Escape([string]$character))
        }
        $index++
    }
    $null = $pattern.Append('\z')
    return New-Object regex -ArgumentList $pattern.ToString(), ([Text.RegularExpressions.RegexOptions]::CultureInvariant)
}

function Test-AnyGlob([string]$Path, $Patterns) {
    foreach ($pattern in $Patterns) { if ($pattern.IsMatch($Path)) { return $true } }
    return $false
}

function Read-ImpactMap([string]$Path) {
    $map = ConvertTo-PlainData ([IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8) | ConvertFrom-Json)
    if ($map -isnot [Collections.IDictionary] -or $map['schema'] -ne 1 -or
        $map['targets'] -isnot [Collections.IDictionary] -or $map['rules'] -isnot [Collections.IList] -or
        $map['fallback'] -isnot [Collections.IDictionary] -or $map['always'] -isnot [Collections.IList] -or
        $map['cargo'] -isnot [Collections.IDictionary]) {
        throw 'Invalid change-impact map schema.'
    }
    $referenced = @($map['always']) + @($map['fallback']['targets'])
    foreach ($rule in $map['rules']) { $referenced += @($rule['targets']) }
    foreach ($id in $referenced) {
        if (!$map['targets'].Contains($id)) { throw "The change-impact map references an unknown target: $id" }
    }
    return $map
}

function Format-Argument([string]$Value) {
    if ($Value -match '[\s"]') { return '"' + $Value.Replace('"', '\"') + '"' }
    return $Value
}

function Get-ScriptHost([string]$Script) {
    # The host a script target needs, read from its '#requires -Version' line.
    $path = Join-Path $repo $Script
    if (Test-Path -LiteralPath $path -PathType Leaf) {
        foreach ($line in @(Get-Content -LiteralPath $path -TotalCount 5)) {
            if ($line -match '^\s*#requires\s+-Version\s+(\d+)') {
                if ([int]$Matches[1] -ge 6) { return 'pwsh -NoProfile -File' }
                break
            }
        }
    }
    return 'powershell -NoProfile -ExecutionPolicy Bypass -File'
}

function Get-TargetCommand($Map, [string]$Id) {
    $target = $Map['targets'][$Id]
    switch ($target['kind']) {
        'cargo-test' {
            $parts = @('cargo') + @($Map['cargo']['baseArguments']) +
                @('--target', $Map['cargo']['target'], '--manifest-path', $target['manifest'])
            if ($target['lib']) { $parts += '--lib' }
            foreach ($name in @($target['bins'])) { $parts += @('--bin', $name) }
            foreach ($name in @($target['tests'])) { $parts += @('--test', $name) }
            $parts += '--'
            $parts += @($target['filters'])
            if ($target['ignored']) { $parts += '--ignored' }
            $parts += '--test-threads=1'
            return (@($parts | ForEach-Object { Format-Argument ([string]$_) }) -join ' ')
        }
        'script' {
            $command = "$(Get-ScriptHost $target['script']) $($target['script'])"
            if ($target.Contains('args') -and $target['args']) { $command += " $($target['args'])" }
            return $command
        }
        'hancom-kit' {
            return "Run the Hangul 2024 kit in $($target['kit']) on a PC with Hangul 2024, then pass its " +
                "$($target['result']) (kind $($target['resultKind'])) to scripts/Invoke-NativeIntegratedRegression.ps1 " +
                "$($target['runnerParameter']) <path>"
        }
        default { throw "Unknown target kind for ${Id}: $($target['kind'])" }
    }
}

function Get-GitPaths([string[]]$Arguments) {
    $lines = & git -C $repo -c core.quotepath=false @Arguments
    if ($LASTEXITCODE -ne 0) { throw "git $($Arguments -join ' ') failed." }
    return @($lines | Where-Object { $_ })
}

$map = Read-ImpactMap $MapPath
$base = $null
$head = $null
$changed = @()
if ($PSCmdlet.ParameterSetName -eq 'Diff') {
    $base = [string](Get-GitPaths @('rev-parse', '--verify', "$BaseRef^{commit}") | Select-Object -First 1)
    $head = [string](Get-GitPaths @('rev-parse', '--verify', "$HeadRef^{commit}") | Select-Object -First 1)
    # --no-renames reports a rename as a deletion and an addition, so both the old and the new path count.
    $changed = Get-GitPaths @('diff', '--name-only', '--no-renames', "$base...$head")
    if ($IncludeWorkingTree) {
        $changed += Get-GitPaths @('diff', '--name-only', '--no-renames', 'HEAD')
        $changed += Get-GitPaths @('ls-files', '--others', '--exclude-standard')
    }
} elseif ($PSCmdlet.ParameterSetName -eq 'Paths') {
    $changed = $ChangedPath
}
$changed = @($changed | ForEach-Object { $_.Replace('\', '/').TrimStart('/') } | Where-Object { $_ } |
    Sort-Object -Unique -CaseSensitive)

$documentation = @($map['documentation'] | ForEach-Object { ConvertTo-GlobRegex $_ })
$rules = @(foreach ($rule in $map['rules']) {
    [pscustomobject]@{
        Id = $rule['id']
        Patterns = @($rule['paths'] | ForEach-Object { ConvertTo-GlobRegex $_ })
        Targets = @($rule['targets'])
    }
})

$why = [ordered]@{}
function Add-Target([string]$Id, [string]$Reason) {
    if (!$why.Contains($Id)) { $why[$Id] = New-Object 'Collections.Generic.List[string]' }
    if (!$why[$Id].Contains($Reason)) { $why[$Id].Add($Reason) }
}

$matchedRules = [ordered]@{}
$unmatchedSource = New-Object 'Collections.Generic.List[string]'
$documentationPaths = New-Object 'Collections.Generic.List[string]'
$otherPaths = New-Object 'Collections.Generic.List[string]'
$sourceChanged = $false
$fallbackUsed = $false

if ($All) {
    $fallbackUsed = $true
    foreach ($id in @($map['targets'].Keys)) { Add-Target $id 'all' }
} else {
    foreach ($path in $changed) {
        $isSource = $false
        foreach ($prefix in $map['fallback']['sourcePrefixes']) {
            if ($path.StartsWith($prefix, [StringComparison]::Ordinal)) { $isSource = $true; break }
        }
        $matched = $false
        foreach ($rule in $rules) {
            if (!(Test-AnyGlob $path $rule.Patterns)) { continue }
            $matched = $true
            if (!$matchedRules.Contains($rule.Id)) { $matchedRules[$rule.Id] = New-Object 'Collections.Generic.List[string]' }
            $matchedRules[$rule.Id].Add($path)
            foreach ($id in $rule.Targets) { Add-Target $id $rule.Id }
        }
        if ($matched) {
            if ($isSource) { $sourceChanged = $true }
            continue
        }
        if (Test-AnyGlob $path $documentation) { $documentationPaths.Add($path); continue }
        if ($isSource) {
            $sourceChanged = $true
            $unmatchedSource.Add($path)
        } else {
            $otherPaths.Add($path)
        }
    }
    if ($unmatchedSource.Count) {
        $fallbackUsed = $true
        foreach ($id in $map['fallback']['targets']) { Add-Target $id 'fallback' }
    }
    if ($sourceChanged) {
        foreach ($id in $map['always']) { Add-Target $id 'always' }
    }
}

$selected = @(foreach ($id in @($map['targets'].Keys)) {
    if (!$why.Contains($id)) { continue }
    $target = $map['targets'][$id]
    if ($Layer -and $target['layer'] -cnotin $Layer) { continue }
    [ordered]@{
        id = $id
        layer = $target['layer']
        kind = $target['kind']
        command = Get-TargetCommand $map $id
        needs = @($target['needs'])
        why = @($why[$id])
    }
})

$summary = [ordered]@{}
foreach ($name in $map['layers']) {
    $summary[$name] = @($selected | Where-Object { $_['layer'] -ceq $name }).Count
}

$result = [ordered]@{
    schema = 1
    mapSha256 = (Get-FileHash -LiteralPath $MapPath -Algorithm SHA256).Hash.ToLowerInvariant()
    base = $base
    head = $head
    all = [bool]$All
    layerFilter = @($Layer | Where-Object { $_ })
    changedPaths = $changed
    matchedRules = @(foreach ($id in @($matchedRules.Keys)) { [ordered]@{ id = $id; paths = @($matchedRules[$id]) } })
    unmatchedSourcePaths = @($unmatchedSource)
    documentationPaths = @($documentationPaths)
    unmappedOtherPaths = @($otherPaths)
    fallbackUsed = $fallbackUsed
    targets = $selected
    hancomRequired = [bool](@($selected | Where-Object { $_['layer'] -ceq 'hancom' }).Count)
    summaryByLayer = $summary
}

if ($OutputPath) {
    $destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputPath)
    if (Test-Path -LiteralPath $destination) { throw 'The impact output path already exists.' }
    [IO.File]::WriteAllText($destination, ($result | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
}

[pscustomobject]$result
