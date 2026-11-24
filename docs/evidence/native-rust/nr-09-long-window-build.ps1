param([Parameter(Mandatory)][string]$OriginalWorkspace, [Parameter(Mandatory)][string]$CargoTarget)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$root = (Resolve-Path "$repo/build/rhwp-wrap/nr-09-task-12").Path
$target = (Resolve-Path -LiteralPath $CargoTarget).Path
if (!$target.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Use the isolated target directory from the integrated Cargo build'
}
$release = Join-Path $target 'x86_64-pc-windows-gnu/release'
$fingerprintRoot = Join-Path $release '.fingerprint'
$fingerprints = @(Get-ChildItem -LiteralPath $fingerprintRoot -Directory)
$appJson = @($fingerprints | Where-Object Name -like 'jueony-editor-native-*' |
    ForEach-Object { Join-Path $_.FullName 'lib-jueony_editor_native.json' } |
    Where-Object { Test-Path -LiteralPath $_ } |
    ForEach-Object { Get-Content -LiteralPath $_ -Raw | ConvertFrom-Json } |
    Where-Object features -eq '[]')
if ($appJson.Count -ne 1) { throw 'Expected one default integrated release library fingerprint' }
$appFingerprint = $appJson[0]
$deps = Join-Path $release 'deps'
$externs = foreach ($dep in $appFingerprint.deps) {
    $name = $dep[1]
    $hash = [Convert]::ToHexString([BitConverter]::GetBytes([uint64]$dep[3])).ToLowerInvariant()
    $match = $fingerprints |
        Where-Object { $_.Name -replace '-[0-9a-f]+$', '' -replace '-', '_' -eq $name } |
        ForEach-Object { Join-Path $_.FullName "lib-$name" } |
        Where-Object { (Test-Path -LiteralPath $_) -and ([IO.File]::ReadAllText($_).Trim() -eq $hash) } |
        Select-Object -First 1
    if (!$match) { throw "Missing integrated dependency $name $hash" }
    $suffix = (Split-Path (Split-Path $match -Parent) -Leaf).Split('-')[-1]
    '--extern'
    "$name=$deps/lib$name-$suffix.rlib"
}

$output = (New-Item -ItemType Directory (Join-Path $root ('73-page-window-' + [guid]::NewGuid().ToString('N')))).FullName
$app = (New-Item -ItemType Directory -Force (Join-Path $output 'apps/editor-native')).FullName
Copy-Item "$repo/apps/editor-native/src","$repo/apps/editor-native/tests" $app -Recurse
$reference = (New-Item -ItemType Directory -Force (Join-Path $output 'fixtures/rag-evaluation/workspace-service')).FullName
Copy-Item -LiteralPath "$repo/fixtures/rag-evaluation/workspace-service/service-budget-2026-v2.hwpx" -Destination $reference
Copy-Item -LiteralPath "$repo/fixtures/rag-evaluation/evaluation-cases.json" -Destination (Split-Path $reference)
$preview = Join-Path $app 'src/preview.rs'
$source = [IO.File]::ReadAllText($preview).Replace("`r",'')
$candidate = @'
                let page = self.editor.page_after_caret(version, caret, displayed)
                    .and_then(|(rect, layout)| validate_page(layout, rect.map_or(displayed, |rect| rect.page_index)))
                    .or_else(|_| first_page(&self.editor, version));
'@
$crossover = @'
                let page = if std::env::var_os("JUEONY_NR09_PAGE_TREE_REUSE").is_some() {
                    self.editor.page_after_caret(version, caret, displayed)
                        .and_then(|(rect, layout)| validate_page(layout, rect.map_or(displayed, |rect| rect.page_index)))
                } else {
                    let page_index = self.editor.caret_rect(version, caret).map_or(displayed, |rect| rect.page_index);
                    document_page(&self.editor, version, page_index)
                }.or_else(|_| first_page(&self.editor, version));
'@
if (!$source.Contains($candidate.Replace("`r",''))) { throw 'Committed candidate route changed' }
[IO.File]::WriteAllText($preview, $source.Replace($candidate.Replace("`r",''), $crossover))
$toolchain = Join-Path $OriginalWorkspace '.tools/rustup/toolchains/1.93.1-x86_64-pc-windows-gnu'
$mingw = Join-Path $OriginalWorkspace '.tools/downloads/llvm-mingw-20261117-ucrt-x86_64/bin'
$env:PATH = "$mingw;$env:PATH"
$env:LIBRARY_PATH = Join-Path $toolchain 'lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained'
$env:CARGO_MANIFEST_DIR = Join-Path $repo 'apps/editor-native'
$env:CARGO_PKG_VERSION = '0.1.0'
$env:TEMP = $output
$env:TMP = $output
$flags = @('--edition=2024','--target','x86_64-pc-windows-gnu','-C','opt-level=3',
    '-L',"dependency=$deps",'-L',"dependency=$target/release/deps")
$library = Join-Path $output 'libjueony_editor_native.rlib'
$exe = Join-Path $output 'current-page-window.exe'
Write-Output "regression_window_directory=$output"
& "$toolchain/bin/rustc.exe" @flags @externs --crate-type rlib --crate-name jueony_editor_native --cfg 'feature="model-loopback-tests"' --cfg 'feature="native-isolated-desktop-tests"' -C metadata=nr09integrated "$repo/apps/editor-native/src/lib.rs" -o $library *> "$output/library-build.log"
if ($LASTEXITCODE) { Get-Content "$output/library-build.log" -Tail 40; throw 'Integrated test library build failed' }
& "$toolchain/bin/rustc.exe" @flags @externs --test --crate-name jueony_editor_native --cfg 'feature="native-window-performance"' --cfg 'feature="native-isolated-desktop-tests"' --cfg 'feature="model-loopback-tests"' -C "linker=$mingw/x86_64-w64-mingw32-gcc.exe" --extern "jueony_editor_native=$library" "$app/src/main.rs" -o $exe *> "$output/window-build.log"
if ($LASTEXITCODE) { Get-Content "$output/window-build.log" -Tail 40; throw 'Integrated window test build failed' }
Get-FileHash -LiteralPath $exe
