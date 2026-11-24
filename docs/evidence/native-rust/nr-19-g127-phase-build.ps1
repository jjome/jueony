param([Parameter(Mandatory)][string]$CachedTarget, [Parameter(Mandatory)][string]$OriginalWorkspace, [switch]$CompactRgb)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
Set-Location $repo
$engine = "$OriginalWorkspace/build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json"
$manifest = Get-Content -LiteralPath $engine -Raw | ConvertFrom-Json
$patches = @(Get-ChildItem engine/patches -Filter '*.patch' | Sort-Object Name)
if ($manifest.sourceId -ne '14adbbf83c779371' -or $patches.Count -ne 255 -or $manifest.patches.Count -ne 255) {
    throw 'Unexpected engine preparation'
}
for ($i = 0; $i -lt $patches.Count; $i++) {
    if ($patches[$i].Name -cne $manifest.patches[$i].name -or
        (Get-FileHash -LiteralPath $patches[$i].FullName).Hash -ine $manifest.patches[$i].sha256) { throw 'Patch hash mismatch' }
}
$target = (Resolve-Path -LiteralPath $CachedTarget).Path
$debug = "$target/x86_64-pc-windows-gnu/debug"
$lib = "$debug/deps/libjueony_editor_native-4ea91d0291505687.rlib"
$manifest = Get-Content "$debug/.fingerprint/jueony-editor-native-4ea91d0291505687/lib-jueony_editor_native.json" -Raw | ConvertFrom-Json
$fingerprints = Get-ChildItem "$debug/.fingerprint" -Directory
$externs = foreach ($name in 'windows','pdf_writer','miniz_oxide','tempfile') {
    $dependency = @($manifest.deps | Where-Object { $_[1] -ceq $name })
    if ($dependency.Count -ne 1) { throw "Missing fingerprint for $name" }
    $hash = [Convert]::ToHexString([BitConverter]::GetBytes([uint64]$dependency[0][3])).ToLowerInvariant()
    $file = $fingerprints | Where-Object { $_.Name -replace '-[0-9a-f]+$', '' -replace '-', '_' -eq $name } |
        ForEach-Object { Join-Path $_.FullName "lib-$name" } |
        Where-Object { (Test-Path $_) -and ([IO.File]::ReadAllText($_).Trim() -ceq $hash) } | Select-Object -First 1
    if (!$file) { throw "Missing cached dependency $name" }
    $suffix = (Split-Path (Split-Path $file -Parent) -Leaf).Split('-')[-1]
    '--extern'
    "$name=$debug/deps/lib$name-$suffix.rlib"
}
$out = (New-Item -ItemType Directory -Force 'build/rhwp-wrap/g127-phases').FullName
Copy-Item apps/editor-native/src/n_up.rs $out
function Configure-Probe($name, [scriptblock]$configure) {
    $code = [IO.File]::ReadAllText("$repo/apps/editor-native/src/$name").Replace("`r", '')
    [IO.File]::WriteAllText("$out/$name", (& $configure $code))
}
function Replace-One($code, $old, $new) {
    if ([regex]::Matches($code,[regex]::Escape($old)).Count -ne 1) { throw "Unexpected probe anchor: $old" }
    $code.Replace($old,$new)
}
Configure-Probe 'print_raster.rs' {
    param($code)
    $code = Replace-One $code '    let _apartment = RuntimeApartment::enter()?;' "    let input_start = std::time::Instant::now();`n    let _apartment = RuntimeApartment::enter()?;"
    $code = Replace-One $code '    for index in pages {' "    eprintln!(`"pdf_load_us={}`", input_start.elapsed().as_micros());`n    for index in pages {`n        let raster_start = std::time::Instant::now();"
    Replace-One $code '        if consume(rendered).is_break() {' "        eprintln!(`"page_raster index={index} us={}`", raster_start.elapsed().as_micros());`n        if consume(rendered).is_break() {"
}
Configure-Probe 'print_preview_pdf.rs' {
    param($code)
    $code = Replace-One $code '    write_new_pdf(path, &bytes).map_err(|error| match error {' "    let write_start = std::time::Instant::now();`n    write_new_pdf(path, &bytes).map_err(|error| match error {"
    $code = Replace-One $code '    }.to_owned())?;' "    }.to_owned())?;`n    eprintln!(`"file_write_verify_us={}`", write_start.elapsed().as_micros());"
    $rgb = if ($code.Contains('        let rgb = compact_bgrx(raster.bgrx);')) {
        '        let rgb = compact_bgrx(raster.bgrx);'
    } else { '        let rgb: Vec<_> = ' }
    $code = Replace-One $code $rgb "        let convert_start = std::time::Instant::now();`n$rgb"
    if ($CompactRgb) {
        $code = Replace-One $code '        let rgb: Vec<_> = raster.bgrx.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect();' @'
        let mut rgb = raster.bgrx;
        let pixels = rgb.len() / 4;
        for index in 0..pixels {
            let at = 4 * index;
            let channels = [rgb[at + 2], rgb[at + 1], rgb[at]];
            rgb[3 * index..3 * index + 3].copy_from_slice(&channels);
        }
        rgb.truncate(3 * pixels);
'@
    }
    $code = Replace-One $code '        let encoded = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);' @'
        eprintln!("rgb_convert index={} us={}", raster.index, convert_start.elapsed().as_micros());
        let compress_start = std::time::Instant::now();
        let encoded = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
        eprintln!("deflate index={} us={}", raster.index, compress_start.elapsed().as_micros());
'@
    Replace-One $code '        let pdf = editor.pdf_bytes(opened, 0..count).unwrap();' @'
        let prepare_start = Instant::now();
        let pdf = editor.pdf_bytes(opened, 0..count).unwrap();
        eprintln!("source_pdf_prepare_us={}", prepare_start.elapsed().as_micros());
'@
}
$prefix = @'
mod n_up;
mod print_raster;
use jueony_editor_native::{PageOrientation, PageRect};
use n_up::{NUpLayout, NUpMode, NUpPage, NUpSize};
use print_raster::{PrintRasterPage, render_pages};
'@
$page = Get-Content apps/editor-native/src/page.rs -Raw
$sheet = [regex]::Match($page, '(?s)pub struct Sheet \{.*?impl Sheet \{.*?\r?\n\}').Value
$dip = [regex]::Match($page, 'const DIP_PER_MM[^;]*;').Value
$preview = Get-Content apps/editor-native/src/print_preview.rs -Raw
$layout = [regex]::Match($preview, '(?s)fn preview_sheet_layout\(.*?\r?\n\}').Value
$valid = [regex]::Match($preview, '(?s)fn valid_raster\(.*?\r?\n\}').Value
if (!$sheet -or !$dip -or !$layout -or !$valid) { throw 'Missing shared preview source' }
@($prefix,$dip,$sheet,$layout,$valid,'mod print_preview_pdf;') -join "`n" |
    Set-Content -Encoding utf8NoBOM "$out/main.rs"

$tools = "$OriginalWorkspace/.tools"
$rust = "$tools/rustup/toolchains/1.93.1-x86_64-pc-windows-gnu"
$mingw = "$tools/downloads/llvm-mingw-20261117-ucrt-x86_64/bin"
$env:PATH = "$mingw;$env:PATH"
$env:LIBRARY_PATH = "$rust/lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained"
$binary = if ($CompactRgb) { "$out/phases-compact.exe" } else { "$out/phases.exe" }
if ((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory -lt 2097152) {
    throw 'Less than 2 GiB of physical memory available; no link started'
}
& "$rust/bin/rustc.exe" --edition 2024 --target x86_64-pc-windows-gnu --test -C "linker=$mingw/x86_64-w64-mingw32-gcc.exe" `
    -L "dependency=$debug/deps" -L "dependency=$target/debug/deps" --extern "jueony_editor_native=$lib" @externs "$out/main.rs" -o $binary
if ($LASTEXITCODE) { throw 'Targeted probe build failed' }
Get-FileHash $lib,$binary
