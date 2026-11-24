param([Parameter(Mandatory)][string]$Scratch)
$ErrorActionPreference = 'Stop'
$probe = Join-Path $PSScriptRoot 'nr-09-a9741aba-phase-probe.ps1'
$script = [IO.File]::ReadAllText($probe)
$script = $script.Replace('$PSScriptRoot', "'" + $PSScriptRoot.Replace("'", "''") + "'")
$script = $script.Replace('a9741abaf109d03f29804e6949d8295a74478a87', 'f2734e6de57a2dc97aa5427df538c9be3c9c6331')
$script = $script.Replace('    $code = [IO.File]::ReadAllText($file)', ('    $anchor = $anchor.Replace("' + [char]96 + 'r", '''')' + [char]10 + '    $code = [IO.File]::ReadAllText($file)'))
$source = & ([scriptblock]::Create($script)) -Scratch $Scratch
$rendering = Join-Path $source 'build/rhwp-wrap/pinned-rhwp/src/document_core/queries/rendering.rs'
$code = [IO.File]::ReadAllText($rendering)
$function = $code.IndexOf('    pub(crate) fn paginate_if_needed')
$call = '            self.paginate();'
$index = $code.IndexOf($call, $function)
if ($index -lt 0 -or $index -gt $function + 200) { throw 'Pagination anchor changed' }
$code = $code.Remove($index, $call.Length).Insert($index, @"
            let phase = std::time::Instant::now();
            self.paginate();
            eprintln!("phase paginate_us={}", phase.elapsed().as_micros());
"@)
[IO.File]::WriteAllText($rendering, $code)
# The fixed baseline declares 1637 twice. Use an unused ID only in the probe copy.
$menu = Join-Path $source 'apps/editor-native/src/document_menu.rs'
$code = [IO.File]::ReadAllText($menu)
if (!$code.Contains('ReadSelection = 1637,') -or $code -match '=\s*1638\b') {
    throw 'Unexpected baseline menu discriminants'
}
[IO.File]::WriteAllText($menu, $code.Replace('ReadSelection = 1637,', 'ReadSelection = 1638,'))
$source
