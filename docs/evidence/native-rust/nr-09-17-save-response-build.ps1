param(
    [Parameter(Mandatory)] [string] $Cache,
    [Parameter(Mandatory)] [string] $Tools,
    [Parameter(Mandatory)] [string] $Scratch,
    [switch] $MetadataOnly
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$target = 'x86_64-pc-windows-gnu'
$toolchain = Join-Path $Tools "rustup/toolchains/1.93.1-$target"
$mingw = Join-Path $Tools 'downloads/llvm-mingw-20261117-ucrt-x86_64/bin'
$rustc = Join-Path $toolchain 'bin/rustc.exe'
$release = Join-Path $Cache "target/$target/release"
$deps = Join-Path $release deps
$expected = '60bbf9906dd7527616fc995d59b880a5834b6f1b'
$commit = git -C $repo rev-parse HEAD
if ($commit -ne $expected) {
    git -C $repo diff --quiet $expected -- apps engine
    if ($LASTEXITCODE) { throw 'Product source differs from benchmark baseline.' }
}
git -C $repo diff --quiet $expected -- apps engine
if ($LASTEXITCODE) { throw 'Worktree product source differs from benchmark baseline.' }
$receipt = Get-Content (Join-Path $Cache receipt.json) -Raw | ConvertFrom-Json
$lockHash = (Get-FileHash (Join-Path $repo 'apps/editor-native/Cargo.lock')).Hash
if ($receipt.sourceCommit -ne '888b4e2b20178d80a9b04635527487f28f5a83fc' -or
    $receipt.sourceManifestSha256 -ne 'f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539' -or
    $receipt.cargoLockSha256 -ne $lockHash -or $receipt.target -ne $target) {
    throw 'Existing dependency cache provenance differs.'
}
git -C $repo diff --quiet $receipt.sourceCommit $expected -- engine/rhwp-wrap apps/editor-native/Cargo.lock
if ($LASTEXITCODE) { throw 'Engine wrapper or dependency lock changed.' }
$stage = (New-Item -ItemType Directory -Force $Scratch).FullName
$env:TEMP = (New-Item -ItemType Directory -Force (Join-Path $stage tmp)).FullName
$env:TMP = $env:TEMP
$env:PATH = "$mingw;$env:PATH"
$env:LIBRARY_PATH = Join-Path $toolchain "lib/rustlib/$target/lib/self-contained"
$fingerprints = Get-ChildItem (Join-Path $release '.fingerprint') -Directory

function Get-Externs($AppFingerprint) {
    $info = Get-Content $AppFingerprint -Raw | ConvertFrom-Json
    $args = @()
    foreach ($dependency in $info.deps) {
        $name = $dependency[1]
        if ($name -eq 'jueony_document_history_gix') { continue }
        $hash = [Convert]::ToHexString([BitConverter]::GetBytes([uint64] $dependency[3])).ToLowerInvariant()
        $directory = @($fingerprints | Where-Object {
            $marker = Join-Path $_.FullName "lib-$name"
            (Test-Path $marker) -and ((Get-Content $marker -Raw).Trim() -eq $hash)
        })
        if ($directory.Count -ne 1) { throw "Ambiguous cache dependency ${name}: $hash" }
        $suffix = $directory[0].Name.Split('-')[-1]
        $artifact = Join-Path $deps ("lib{0}-{1}.rlib" -f $name,$suffix)
        if (!(Test-Path $artifact)) { throw "Missing $artifact" }
        [pscustomobject]@{ Crate = $name; Hash = (Get-FileHash $artifact).Hash; Path = $artifact } |
            ConvertTo-Json -Compress | Add-Content (Join-Path $stage 'dependencies.jsonl')
        $args += @('--extern', "$name=$artifact")
    }
    return $args
}

function Run-Rustc([string[]] $Arguments) {
    & $rustc @Arguments
    if ($LASTEXITCODE) { throw "rustc exit $LASTEXITCODE" }
}

$common = @('--edition=2024', '--target', $target, '-L', "dependency=$deps",
    '-L', "dependency=$(Join-Path $Cache 'target/release/deps')")
$native = @(Get-ChildItem (Join-Path $release build) -Directory -Filter 'blake3-*' |
    Where-Object { Test-Path (Join-Path $_.FullName out) } |
    ForEach-Object { @('-L', "native=$(Join-Path $_.FullName out)") })
$gixArgs = Get-Externs (Join-Path $release '.fingerprint/jueony-document-history-gix-3e95c080b96c2d4a/lib-jueony_document_history_gix.json')
$editorArgs = Get-Externs (Join-Path $release '.fingerprint/jueony-editor-native-06b64668fe29fb52/lib-jueony_editor_native.json')
$mode = if ($MetadataOnly) { 'metadata' } else { 'link' }
$ext = if ($MetadataOnly) { 'rmeta' } else { 'rlib' }
$gix = Join-Path $stage "libjueony_document_history_gix.$ext"
$editor = Join-Path $stage "libjueony_editor_native.$ext"
$probe = Join-Path $stage $(if ($MetadataOnly) { 'probe.rmeta' } else { 'probe.exe' })
if (!$MetadataOnly) {
    $busy = @(Get-Process cargo,rustc,lld,ld.lld -ErrorAction SilentlyContinue)
    if ($busy.Count) { $busy | Select-Object Id,ProcessName | Out-Host; throw 'Another build is active.' }
    $freeBytes = [uint64](Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory * 1KB
    if ($freeBytes -lt 2GB) { throw "Less than 2GiB free: $freeBytes bytes." }
}
$opt = @('-C', 'opt-level=2', '-C', 'codegen-units=8')
Run-Rustc ($common + $native + $opt + $gixArgs + @('--crate-type=rlib', '--crate-name=jueony_document_history_gix',
    "--emit=$mode", '-o', $gix, (Join-Path $repo 'apps/editor-native/document-history-gix/src/lib.rs')))
Run-Rustc ($common + $native + $opt + $editorArgs + @('--crate-type=rlib', '--crate-name=jueony_editor_native',
    '--extern', "jueony_document_history_gix=$gix", '-L', "dependency=$stage", "--emit=$mode", '-o', $editor,
    (Join-Path $repo 'apps/editor-native/src/lib.rs')))
Run-Rustc ($common + $native + $opt + @('--crate-name=save_response_probe', '-L', "dependency=$stage",
    '--extern', "jueony_editor_native=$editor", "--emit=$mode", '-C', "linker=$(Join-Path $mingw 'x86_64-w64-mingw32-gcc.exe')",
    '-o', $probe, (Join-Path $PSScriptRoot 'nr-09-17-save-response-probe.rs')))
Get-FileHash $gix,$editor,$probe | Format-List
