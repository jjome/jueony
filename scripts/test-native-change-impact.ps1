#requires -Version 5.1
<#
.SYNOPSIS
Static self-check of scripts/native-verification/change-impact-map.json against the repository tree.

.DESCRIPTION
Runs no test and builds nothing. It checks that every rule glob names at least one tracked file, that
every cargo-test target names test files, binaries and filters that exist in its crate, that every script
target exists, and that Get-NativeChangeImpact.ps1 selects the expected layers for sample changes.
Source files that only the fallback covers are listed; they select the full regression until a rule names
them. Runs in Windows PowerShell 5.1 and PowerShell 7.
#>
[CmdletBinding()]
param(
    [string]$MapPath,
    [string]$RepositoryRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$RepositoryRoot) { $RepositoryRoot = Split-Path -Parent $PSScriptRoot }
$repo = (Resolve-Path -LiteralPath $RepositoryRoot).ProviderPath
if (!$MapPath) { $MapPath = Join-Path $PSScriptRoot 'native-verification/change-impact-map.json' }
$MapPath = (Resolve-Path -LiteralPath $MapPath).ProviderPath
$impactScript = Join-Path $PSScriptRoot 'Get-NativeChangeImpact.ps1'
$failures = New-Object 'Collections.Generic.List[string]'

function ConvertTo-PlainData($Value) {
    # Same conversion as Get-NativeChangeImpact.ps1: ordered dictionaries and arrays in both hosts.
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
    # Same translation as Get-NativeChangeImpact.ps1.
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

$map = ConvertTo-PlainData ([IO.File]::ReadAllText($MapPath, [Text.Encoding]::UTF8) | ConvertFrom-Json)
$tracked = @(& git -C $repo -c core.quotepath=false ls-files)
if ($LASTEXITCODE -ne 0 -or !$tracked.Count) { throw 'git ls-files failed.' }

# 1. Every rule glob names a tracked file.
$ruleRegexes = New-Object 'Collections.Generic.List[object]'
foreach ($rule in $map['rules']) {
    foreach ($glob in $rule['paths']) {
        $regex = ConvertTo-GlobRegex $glob
        $ruleRegexes.Add($regex)
        if (!($tracked | Where-Object { $regex.IsMatch($_) } | Select-Object -First 1)) {
            $failures.Add("Rule $($rule['id']) glob matches no tracked file: $glob")
        }
    }
    foreach ($id in $rule['targets']) {
        if (!$map['targets'].Contains($id)) { $failures.Add("Rule $($rule['id']) names an unknown target: $id") }
    }
}
'PASS rule globs checked.'

# 2. Targets name real tests, binaries, filters and scripts.
$sourceCache = @{}
function Get-CrateSource([string]$Directory) {
    if (!$sourceCache.ContainsKey($Directory)) {
        $text = New-Object Text.StringBuilder
        foreach ($file in Get-ChildItem -LiteralPath (Join-Path $Directory 'src') -Recurse -File -Filter '*.rs') {
            $null = $text.AppendLine([IO.File]::ReadAllText($file.FullName))
        }
        $sourceCache[$Directory] = $text.ToString()
    }
    return $sourceCache[$Directory]
}
foreach ($id in @($map['targets'].Keys)) {
    $target = $map['targets'][$id]
    switch ($target['kind']) {
        'cargo-test' {
            $directory = Join-Path $repo (Split-Path -Parent $target['manifest'])
            if (!(Test-Path -LiteralPath (Join-Path $repo $target['manifest']) -PathType Leaf)) {
                $failures.Add("Target ${id}: manifest is missing.")
                continue
            }
            foreach ($name in @($target['tests'])) {
                if (!(Test-Path -LiteralPath (Join-Path $directory "tests/$name.rs") -PathType Leaf) -and
                    !(Test-Path -LiteralPath (Join-Path $directory "tests/$name/main.rs") -PathType Leaf)) {
                    $failures.Add("Target ${id}: integration test tests/$name.rs is missing.")
                }
            }
            foreach ($name in @($target['bins'])) {
                $isMain = ($name -ceq (Split-Path -Leaf $directory)) -or ($name -ceq 'jueony-editor-native')
                if (!$isMain -and !(Test-Path -LiteralPath (Join-Path $directory "src/bin/$name.rs") -PathType Leaf) -and
                    !(Test-Path -LiteralPath (Join-Path $directory "src/bin/$name/main.rs") -PathType Leaf)) {
                    $failures.Add("Target ${id}: binary src/bin/$name.rs is missing.")
                }
            }
            $source = Get-CrateSource $directory
            foreach ($filter in @($target['filters'])) {
                $leaf = @($filter.TrimEnd(':').Split([string[]]@('::'), [StringSplitOptions]::RemoveEmptyEntries))[-1]
                if (!$source.Contains($leaf)) { $failures.Add("Target ${id}: filter '$filter' names nothing in the crate source.") }
            }
        }
        'script' {
            if (!(Test-Path -LiteralPath (Join-Path $repo $target['script']) -PathType Leaf)) {
                $failures.Add("Target ${id}: script $($target['script']) is missing.")
            }
        }
        'hancom-kit' {
            foreach ($path in $target['kit'], $target['corpus']) {
                if (!(Test-Path -LiteralPath (Join-Path $repo $path))) { $failures.Add("Target ${id}: $path is missing.") }
            }
        }
        default { $failures.Add("Target ${id}: unknown kind $($target['kind']).") }
    }
}
'PASS targets checked.'

# 2b. Every test target Cargo discovers is mapped: tests/<name>.rs, tests/<name>/main.rs and binaries
# (src/bin/<name>.rs, src/bin/<name>/main.rs) that contain unit tests. An integration test belongs to one group.
$named = @{}
foreach ($id in @($map['targets'].Keys)) {
    $target = $map['targets'][$id]
    if ($target['kind'] -cne 'cargo-test') { continue }
    foreach ($pair in @(@('tests', 'test'), @('bins', 'bin'))) {
        foreach ($name in @($target[$pair[0]])) {
            if (!$name) { continue }
            $key = "$($target['manifest'])|$($pair[1])|$name"
            if (!$named.ContainsKey($key)) { $named[$key] = New-Object 'Collections.Generic.List[string]' }
            $named[$key].Add($id)
        }
    }
}
foreach ($key in @($named.Keys)) {
    $parts = $key.Split('|')
    if ($parts[1] -ceq 'test' -and $named[$key].Count -gt 1) {
        $failures.Add("Integration test $($parts[2]) is listed by more than one target: $($named[$key] -join ', ')")
    }
}
$discovered = 0
foreach ($manifest in 'apps/editor-native/Cargo.toml', 'engine/rhwp-wrap/Cargo.toml') {
    $crate = Join-Path $repo (Split-Path -Parent $manifest)
    foreach ($pair in @(@('tests', 'test'), @('src/bin', 'bin'))) {
        $folder = Join-Path $crate $pair[0]
        if (!(Test-Path -LiteralPath $folder -PathType Container)) { continue }
        foreach ($entry in Get-ChildItem -LiteralPath $folder -Force) {
            if ($entry.PSIsContainer) {
                $source = Join-Path $entry.FullName 'main.rs'
                if (!(Test-Path -LiteralPath $source -PathType Leaf)) { continue }
                $name = $entry.Name
            } elseif ($entry.Extension -ceq '.rs') {
                $source = $entry.FullName
                $name = $entry.BaseName
            } else { continue }
            if ($pair[1] -ceq 'bin' -and ![IO.File]::ReadAllText($source).Contains('#[test]')) { continue }
            $discovered++
            if (!$named.ContainsKey("$manifest|$($pair[1])|$name")) {
                $failures.Add("Test target on disk is missing from the map: $manifest $($pair[1]) $name")
            }
        }
    }
}
if ($discovered -lt 100) { $failures.Add("Only $discovered test targets were discovered; the tree was not found.") }
"PASS $discovered test targets on disk checked against the map."

# 3. Source files covered only by the fallback.
$fallbackOnly = New-Object 'Collections.Generic.List[string]'
foreach ($path in $tracked) {
    if (!$path.EndsWith('.rs', [StringComparison]::Ordinal)) { continue }
    $isSource = $false
    foreach ($prefix in $map['fallback']['sourcePrefixes']) {
        if ($path.StartsWith($prefix, [StringComparison]::Ordinal)) { $isSource = $true; break }
    }
    if (!$isSource) { continue }
    if (!($ruleRegexes | Where-Object { $_.IsMatch($path) } | Select-Object -First 1)) { $fallbackOnly.Add($path) }
}
"INFO $($fallbackOnly.Count) Rust source files are covered only by the fallback (full regression):"
$fallbackOnly | ForEach-Object { "  $_" }

# 4. Sample selections.
function Get-Selection([string[]]$Paths) {
    return & $impactScript -ChangedPath $Paths -MapPath $MapPath -RepositoryRoot $repo
}
function Get-SelectedIds($Selection) {
    return @($Selection.targets | ForEach-Object { $_['id'] })
}
function Assert-Selection([string]$Name, [scriptblock]$Condition, $Selection) {
    if (!(& $Condition $Selection)) {
        $failures.Add("Sample '$Name' selected: $((Get-SelectedIds $Selection) -join ', ')")
    } else { "PASS sample $Name" }
}
Assert-Selection 'documentation only' { param($s) @($s.targets).Count -eq 0 -and !$s.fallbackUsed } `
    (Get-Selection @('docs/native-editor-release-check.md', 'apps/editor-native/.dosa/bin/jueony-doc.md'))
Assert-Selection 'engine pin reaches every layer' {
    param($s) $s.summaryByLayer['wrapper'] -gt 0 -and $s.summaryByLayer['app'] -gt 0 -and
        $s.summaryByLayer['package'] -gt 0 -and $s.summaryByLayer['hancom'] -gt 0 -and $s.hancomRequired
} (Get-Selection @('engine/patches/9999-sample.patch'))
Assert-Selection 'model runtime includes the institution policy target' {
    param($s) @(Get-SelectedIds $s | Where-Object { $_ -ceq 'app-lib-institution-policy' }).Count -eq 1
} (Get-Selection @('apps/editor-native/src/model_runtime/openai.rs'))
Assert-Selection 'unmapped source uses the fallback' {
    param($s) $s.fallbackUsed -and @(Get-SelectedIds $s | Where-Object { $_ -ceq 'app-full' }).Count -eq 1
} (Get-Selection @('apps/editor-native/src/zz_unmapped_sample_module.rs'))
Assert-Selection 'package script reaches package targets only' {
    param($s) $s.summaryByLayer['package'] -gt 0 -and $s.summaryByLayer['wrapper'] -eq 0 -and !$s.hancomRequired
} (Get-Selection @('scripts/Install-NativeEditorPortable.ps1'))
Assert-Selection 'R15 shared engine identity reaches the wrapper record and the editor record' {
    param($s) $ids = Get-SelectedIds $s
    @($ids | Where-Object { $_ -ceq 'wrapper-it-r15-record' -or $_ -ceq 'app-it-document-facade' }).Count -eq 2 -and !$s.fallbackUsed
} (Get-Selection @('engine/rhwp-wrap/tests/r15_support/engine_identity.rs'))
Assert-Selection 'Windows PowerShell scripts are run with powershell, PowerShell 7 scripts with pwsh' {
    param($s) $commands = @($s.targets | ForEach-Object { [string]$_['command'] })
    @($commands | Where-Object { $_ -like 'powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-native-change-impact.ps1*' }).Count -eq 1 -and
        @($commands | Where-Object { $_ -like 'pwsh -NoProfile -File scripts/Verify-NativeRelease.ps1*' }).Count -eq 1
} (Get-Selection @('scripts/Get-NativeChangeImpact.ps1'))

if ($failures.Count) { throw ("Change-impact map self-check failed:`n - " + ($failures -join "`n - ")) }
'PASS change-impact map self-check.'
