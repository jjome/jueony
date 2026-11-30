#requires -Version 7.0
<#
.SYNOPSIS
Selects the verification targets that a set of changed paths requires.

.DESCRIPTION
Reads scripts/native-verification/change-impact-map.json. Each changed path is matched against the rule
globs ('**' crosses directories, '*' and '?' stay inside one path segment, matching is case-sensitive on
forward-slash paths). A source path that no rule matches selects the fallback targets. Documentation-only
changes select nothing. The script reads Git metadata and the map; it runs no test.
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

function ConvertTo-GlobRegex([string]$Glob) {
    $pattern = [Text.StringBuilder]::new('\A')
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
    return [regex]::new($pattern.ToString(), [Text.RegularExpressions.RegexOptions]::CultureInvariant)
}

function Test-AnyGlob([string]$Path, $Patterns) {
    foreach ($pattern in $Patterns) { if ($pattern.IsMatch($Path)) { return $true } }
    return $false
}

function Read-ImpactMap([string]$Path) {
    $map = Get-Content -LiteralPath $Path -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable -Depth 12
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

function Get-TargetCommand($Map, [string]$Id) {
    $target = $Map['targets'][$Id]
    switch ($target['kind']) {
        'cargo-test' {
            $parts = @('cargo') + @($Map['cargo']['baseArguments']) +
                @('--target', $Map['cargo']['target'], '--manifest-path', $target['manifest'])
            if ($target['lib']) { $parts += '--lib' }
            foreach ($name in $target['bins']) { $parts += @('--bin', $name) }
            foreach ($name in $target['tests']) { $parts += @('--test', $name) }
            $parts += '--'
            $parts += @($target['filters'])
            if ($target['ignored']) { $parts += '--ignored' }
            $parts += '--test-threads=1'
            return (@($parts | ForEach-Object { Format-Argument ([string]$_) }) -join ' ')
        }
        'script' {
            $command = "pwsh -NoProfile -File $($target['script'])"
            if ($target['args']) { $command += " $($target['args'])" }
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
    if (!$why.Contains($Id)) { $why[$Id] = [Collections.Generic.List[string]]::new() }
    if (!$why[$Id].Contains($Reason)) { $why[$Id].Add($Reason) }
}

$matchedRules = [ordered]@{}
$unmatchedSource = [Collections.Generic.List[string]]::new()
$documentationPaths = [Collections.Generic.List[string]]::new()
$otherPaths = [Collections.Generic.List[string]]::new()
$sourceChanged = $false
$fallbackUsed = $false

if ($All) {
    $fallbackUsed = $true
    foreach ($id in $map['targets'].Keys) { Add-Target $id 'all' }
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
            if (!$matchedRules.Contains($rule.Id)) { $matchedRules[$rule.Id] = [Collections.Generic.List[string]]::new() }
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

$selected = @(foreach ($id in $map['targets'].Keys) {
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
    $summary[$name] = @($selected | Where-Object { $_.layer -ceq $name }).Count
}

$result = [ordered]@{
    schema = 1
    mapSha256 = (Get-FileHash -LiteralPath $MapPath -Algorithm SHA256).Hash.ToLowerInvariant()
    base = $base
    head = $head
    all = [bool]$All
    layerFilter = @($Layer | Where-Object { $_ })
    changedPaths = $changed
    matchedRules = @(foreach ($id in $matchedRules.Keys) { [ordered]@{ id = $id; paths = @($matchedRules[$id]) } })
    unmatchedSourcePaths = @($unmatchedSource)
    documentationPaths = @($documentationPaths)
    unmappedOtherPaths = @($otherPaths)
    fallbackUsed = $fallbackUsed
    targets = $selected
    hancomRequired = [bool](@($selected | Where-Object { $_.layer -ceq 'hancom' }).Count)
    summaryByLayer = $summary
}

if ($OutputPath) {
    $destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputPath)
    if (Test-Path -LiteralPath $destination) { throw 'The impact output path already exists.' }
    $result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $destination -Encoding utf8NoBOM
}

[pscustomobject]$result
