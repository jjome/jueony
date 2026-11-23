param(
    [Parameter(Mandatory)]
    [string]$ToolsRoot,
    [switch]$Window,
    [string]$PdfTextTool
)

$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$output = (New-Item -ItemType Directory -Force "$project/build/rhwp-wrap/nr22-validation").FullName
$tools = (Resolve-Path -LiteralPath $ToolsRoot).Path
$env:RUSTUP_HOME = Join-Path $tools 'rustup'
$env:CARGO_HOME = Join-Path $tools 'cargo'
$env:RUSTUP_TOOLCHAIN = '1.93.1-x86_64-pc-windows-gnu'
$mingw = Join-Path $tools 'downloads/llvm-mingw-20261117-ucrt-x86_64/bin'
$env:LIBRARY_PATH = Join-Path $env:RUSTUP_HOME "toolchains/$env:RUSTUP_TOOLCHAIN/lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $mingw 'x86_64-w64-mingw32-gcc.exe'
$env:PATH = "$mingw;$env:CARGO_HOME/bin;$env:PATH"
$env:TEMP = (New-Item -ItemType Directory -Force "$output/temp").FullName
$env:TMP = $env:TEMP

$cargo = Join-Path $env:CARGO_HOME 'bin/cargo.exe'
$common = @(
    'test', '--locked', '--offline', '-j', '1',
    '--target', 'x86_64-pc-windows-gnu',
    '--manifest-path', "$project/apps/editor-native/Cargo.toml",
    '--target-dir', "$output/target"
)
& $cargo @common --lib reference_ -- --nocapture
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$pdfArgs = @()
if ($PdfTextTool) {
    $env:JUEONY_PDFTOTEXT = (Resolve-Path -LiteralPath $PdfTextTool).Path
    $pdfArgs = @('--', '--include-ignored')
}
& $cargo @common --lib temporary_references::tests @pdfArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

& $cargo @common --lib pdf_reference::tests @pdfArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if ($PdfTextTool) {
    & $cargo @common --lib pdf_only_explicitly_approved_text_crosses_the_sender_contract @pdfArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

if ($Window) {
    & $cargo @common --bin jueony-editor-native approved_workspace_source_is_rechecked_for_external_changes
    exit $LASTEXITCODE
}
