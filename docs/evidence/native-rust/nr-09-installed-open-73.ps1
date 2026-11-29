param([string]$OldKit,[string]$NewKit,[string]$FixtureDirectory,[string]$Output,[switch]$PreflightOnly,
    [switch]$PortableE2b459cd,[switch]$FingerprintsOnly,
    [ValidateSet('e2b459cd','a43c59f9')][string]$PortableNewProduct='e2b459cd',
    [ValidatePattern('^[0-9a-fA-F]{40}$')][string]$NewKitCommit,
    [ValidatePattern('^[0-9a-fA-F]{64}$')][string]$NewKitManifestSha256,
    [ValidateSet('hwp','hwpx')][string]$PairFormat,[ValidateRange(0,999)][int]$PairIndex,
    [ValidateSet('old','new')][string]$FirstProduct)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/../../..").Path
if (($NewKitCommit -or $NewKitManifestSha256) -and
    (!$NewKitCommit -or !$NewKitManifestSha256 -or !$PortableE2b459cd -or $PSBoundParameters.ContainsKey('PortableNewProduct'))) {
    throw 'A sealed candidate requires -PortableE2b459cd, -NewKitCommit and -NewKitManifestSha256 without -PortableNewProduct.'
}
$kits = @(
    @{ id='5583959d'; path=$OldKit; gui='8A431355E073372B0667F3FA60D358D5C332CCCC45D6FD9114EB928A0B46A858'; manifest='38B082A8753A0631BB33B67429F8D095FD6DF46078E65E5AC7163CCFD3838EA2' },
    @{ id='1838b81b'; path=$NewKit; gui='FEA2B585BE1ED66C77C8B7AC6984CCB08861A6EF749479E1E72A98DAC8E68680'; manifest='DF138F33E19F255C1506088695E27F2FFF2653A5309CB02E2841419A7B949260' }
)
$engineHash = 'F7B313C66EC97EF58B208DBF281AF11678A204301C2455F8D123234D16AE3539'
if ($PortableE2b459cd) {
    $kits = @(
        @{ id='4bde1a73'; path=$OldKit; gui='9CE521B25F2AAA2BD7AA0F1A882616CA2D6FABB87AA8C876C55D612BC7C28532'; manifest='36F66A3662A552BADF00E3C0AF9B95AE4FE4E9B41C86DB3B66757AC506519177' },
        @{ id='e2b459cd'; path=$NewKit; gui='0152303DC587D24F1FBC6ABE7FE2227B2D592C93CC05D3E359C79AA45C5B33ED'; manifest='E490C9A2D683165F05B1CAC9A6A8984E8AF382C6D00C56C1375690F0B285E516' }
    )
    $engineHash = 'D6DAC3BAA7E2B64CE44CFECB2E7D0C1F2A60C1C8BC2BB89E804EA3A44D2B9293'
    if ($PortableNewProduct -eq 'a43c59f9') {
        $kits[1] = @{ id='a43c59f9'; path=$NewKit; gui='FBDD2541C54AA3006E298B6C2CB8865072C7DB3DEB117B3DEEC1822373959A01'; manifest='01FF774064CB4F7BC2D4E8B232C5D2AC7DDDA08CEE5B71FF03A98C0F0E0B710D' }
    }
}

if ($NewKitCommit) {
    $verified = & "$repo/scripts/Package-NativeEditor.ps1" -VerifyDirectory (Join-Path $NewKit 'package') `
        -ExpectedManifestSha256 $NewKitManifestSha256
    $candidate = $verified.Directory
    $package = Get-Content -LiteralPath (Join-Path $candidate 'package.json') -Raw | ConvertFrom-Json
    $build = Get-Content -LiteralPath (Join-Path $candidate 'native-build.json') -Raw | ConvertFrom-Json
    $commit = $NewKitCommit.ToLowerInvariant()
    if ($build.sourceCommit -cne $commit -or $commit.StartsWith($kits[0].id, [StringComparison]::Ordinal)) {
        throw 'Candidate build receipt does not establish the supplied distinct commit.'
    }
    $gui = $package.files | Where-Object path -CEQ 'jueony-editor-native.exe'
    $kits[1] = @{
        id=$commit; path=$NewKit; gui=$gui.sha256.ToUpperInvariant()
        manifest=$verified.ManifestSha256.ToUpperInvariant(); engine=$package.engine.sourceManifestSha256.ToUpperInvariant()
    }
}
$hashes = [ordered]@{
    hwp='B1456EA500E6BFBA439F826D952986F7A3359028161B1405FA674F217F960A7A'
    hwpx='8789FC18599CE4C5C12CB51F0A98FDF506E51CAAB51DC7318F29C2F9DAF021CF'
}
foreach ($kit in $kits) {
    if (!$kit.engine) { $kit.engine = $engineHash }
    $kit.exe = (Resolve-Path "$($kit.path)/package/jueony-editor-native.exe").Path
    if ((Get-FileHash $kit.exe).Hash -cne $kit.gui -or
        (Get-FileHash "$($kit.path)/package/package.json").Hash -cne $kit.manifest -or
        (Get-FileHash "$($kit.path)/package/engine-source.json").Hash -cne $kit.engine) {
        throw "Kit fingerprint mismatch: $($kit.id)"
    }
}
$sources = @{}
foreach ($format in $hashes.Keys) {
    $sources[$format] = (Resolve-Path "$FixtureDirectory/73-pages-$format.$format").Path
    if ((Get-FileHash $sources[$format]).Hash -cne $hashes[$format]) { throw "Fixture fingerprint mismatch: $format" }
}
if ($FingerprintsOnly) {
    [pscustomobject]@{ kits=@($kits.id); engineSha256=$engineHash; candidateEngineSha256=$kits[1].engine; fixtureSha256=$hashes } |
        ConvertTo-Json -Compress
    return
}
$ast = [scriptblock]::Create((Get-Content "$repo/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
foreach ($name in 'Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess') {
    $fn = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
    . ([scriptblock]::Create($fn.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
Initialize-TestMenu
$out = (New-Item -ItemType Directory $Output).FullName
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Nr09Host {
    [DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
    [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx([In,Out] Memory state);
    [StructLayout(LayoutKind.Sequential)]
    public class Memory { public uint Length=64, Load; public ulong Total, Available, Page, FreePage, Virtual, FreeVirtual, Extended; }
    public static long[] Cpu() {
        if (!GetSystemTimes(out long idle, out long kernel, out long user)) throw new InvalidOperationException("CPU sample failed");
        return new[] { idle, kernel + user };
    }
    public static ulong Available() {
        var state = new Memory();
        if (!GlobalMemoryStatusEx(state)) throw new InvalidOperationException("Memory sample failed");
        return state.Available;
    }
}
'@
function Get-Builders { @(Get-Process cargo,rustc,clang,ld.lld,lld,link -ErrorAction SilentlyContinue).Count }
function Get-Load {
    $before = [Nr09Host]::Cpu()
    $buildersBefore = Get-Builders
    Start-Sleep -Seconds 3
    $after = [Nr09Host]::Cpu()
    [pscustomobject]@{
        cpu=[math]::Round(100*(1-($after[0]-$before[0])/($after[1]-$before[1])),2)
        buildersBefore=$buildersBefore; buildersAfter=(Get-Builders); freeBytes=[Nr09Host]::Available()
    }
}
if ($PreflightOnly) {
    Get-Load | ConvertTo-Json -Compress | Set-Content "$out/preflight.json"
    return
}
if ($PairFormat -and !$PSBoundParameters.ContainsKey('PairIndex')) {
    throw 'PairIndex is required with PairFormat.'
}
if ($FirstProduct -and !$PairFormat) { throw 'FirstProduct requires PairFormat.' }
$pairs = if ($PairFormat) { @($PairIndex) } else { 0..5 }
$formats = if ($PairFormat) { @($PairFormat) } else { $hashes.Keys }
foreach ($pair in $pairs) {
    foreach ($format in $formats) {
        $source = $sources[$format]
        $title = "$([IO.Path]::GetFileName($source)) — Jueony"
        $first = if ($format -eq 'hwp') { $pair % 2 } else { 1 - $pair % 2 }
        if ($FirstProduct) { $first = [int]($FirstProduct -eq 'new') }
        foreach ($index in @($first,(1-$first))) {
            $kit = $kits[$index]
            $load = Get-Load
            [pscustomobject]@{pair=$pair; format=$format; kit=$kit.id; load=$load} |
                ConvertTo-Json -Depth 4 -Compress | Add-Content "$out/load.jsonl"
            if ($load.buildersBefore -or $load.buildersAfter -or $load.cpu -gt 35 -or $load.freeBytes -lt 2GB) {
                throw 'Host load or memory precondition failed.'
            }
            $startedUtc = [DateTime]::UtcNow.ToString('o')
            $timer = [Diagnostics.Stopwatch]::StartNew()
            $editor = Start-TestProcess $kit.exe @($source) $out
            try {
                do {
                    $window = [JueonyPortableQa.Menu]::FindWindow($editor.Id,$title)
                    if ($window -ne [IntPtr]::Zero) { break }
                    if ($editor.HasExited -or $timer.Elapsed.TotalSeconds -gt 15) { throw 'Document window unavailable.' }
                    Start-Sleep -Milliseconds 5
                } while ($true)
                $timer.Stop()
                $observedUtc = [DateTime]::UtcNow.ToString('o')
                $builders = Get-Builders
                if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode) { throw 'Editor did not close normally.' }
                if ((Get-FileHash $source).Hash -cne $hashes[$format]) { throw 'Synthetic source changed.' }
                [pscustomobject]@{pair=$pair; format=$format; kit=$kit.id; milliseconds=$timer.Elapsed.TotalMilliseconds;
                    startedUtc=$startedUtc; observedUtc=$observedUtc; buildersAtWindow=$builders} |
                    ConvertTo-Json -Compress | Add-Content "$out/opens.jsonl"
                if ($builders) { throw 'Build overlap at document window observation.' }
            } finally { Stop-TestProcess $editor; $editor.Dispose() }
        }
    }
}
