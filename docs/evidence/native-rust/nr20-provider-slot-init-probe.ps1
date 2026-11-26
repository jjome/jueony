param(
    [string]$WorkspaceRoot = (Join-Path $PSScriptRoot '../../..'),
    [string]$OutputDirectory = 'build/nr20-slot-init-probe',
    [Parameter(Mandatory)][string]$ToolsRoot,
    [Parameter(Mandatory)][string]$CacheTarget,
    [Parameter(Mandatory)][string]$WindowsRlib
)

$ErrorActionPreference='Stop'
$tools=(Resolve-Path -LiteralPath $ToolsRoot).Path
$t=(Resolve-Path -LiteralPath $CacheTarget).Path
$windows=(Resolve-Path -LiteralPath $WindowsRlib).Path
Push-Location -LiteralPath $WorkspaceRoot
try {
$tr='x86_64-pc-windows-gnu'
$tc="$tools/rustup/toolchains/1.93.1-$tr"
$m="$tools/downloads/llvm-mingw-20261117-ucrt-x86_64/bin"
$env:PATH="$m;$tc/bin;$env:PATH"
$env:CARGO_MANIFEST_DIR=(Resolve-Path apps/editor-native).Path
$env:CARGO_PKG_VERSION='0.1.0'
$r="$tc/bin/rustc.exe"
$o=(New-Item -ItemType Directory -Force $OutputDirectory).FullName
$d="$t/$tr/debug/deps"
$hostdeps="$t/debug/deps"
$a=@('--target',$tr,'-L',"dependency=$d",'-L',"dependency=$hostdeps",'-L',"dependency=$o",'-L',"native=$tc/lib/rustlib/$tr/lib/self-contained",'-C',"linker=$m/x86_64-w64-mingw32-gcc.exe",'-C','link-arg=-lucrt','-C','link-arg=-Wl,--threads=1','-C','strip=debuginfo')
function Externs($map) {
    foreach ($entry in $map.GetEnumerator()) { '--extern'; "$($entry.Key)=$d/lib$($entry.Key)-$($entry.Value).rlib" }
}
$root=(Resolve-Path apps/editor-native/src/model_runtime).Path.Replace('\','/')
$core=Get-Content "$root/mod.rs" -Raw
$tests=Get-Content "$root/tests.rs" -Raw
function Section($source,$from,$to) {
    $start=$source.IndexOf($from)
    if ($start -lt 0) {throw "Missing $from"}
    $stop=$source.IndexOf($to,$start)
    if ($stop -lt 0) {throw "Missing $to"}
    $source.Substring($start,$stop-$start)
}
$h="mod model_runtime {`n" + (Section $core 'use std::{' '#[cfg(windows)]')
$h+="`n#[path=""$root/winhttp.rs""] mod winhttp;`n#[path=""$root/hyperclova.rs""] mod hyperclova;`n#[path=""$root/openai_compatible.rs""] mod openai_compatible;`n"
$h+='pub struct ModelReferenceData; impl ModelReferenceData { fn encode(self, _: &ModelSelection) -> Result<String, ModelFailure> { Err(ModelFailure::ReferenceDataUnsupported) } }'
$h+="`n"+$core.Substring($core.IndexOf('#[cfg(windows)]', $core.IndexOf('mod tests;')))
$h+="`nmod tests {`n"
$h+=Section $tests 'use std::{' 'use super::'
$h+="`nuse super::*;`nuse super::{hyperclova::HyperClovaChatCompletions,winhttp::active_test_requests};`n"
$h+=Section $tests 'const FAKE_KEY:' '#[test]'
$h+="#[test]`n#[ignore = ""requires Windows loopback access""]`n"
$h+=Section $tests 'fn hyperclova_tool_request_stays_on_the_approved_origin' 'fn selected('
$h+=Section $tests 'fn key() -> ApiKey' 'fn generate('
$h+=$tests.Substring($tests.IndexOf('fn listener()'))
$probe=(Resolve-Path docs/evidence/native-rust/nr20-provider-slot-init-probe.rs).Path.Replace('\','/')
$credentials=(Resolve-Path apps/editor-native/src/model_credentials.rs).Path.Replace('\','/')
$h+="`ninclude!(`"$probe`");`n}`n#[path=`"$credentials`"] pub mod model_credentials;`n}"
$profile=Get-Content apps/editor-native/src/profile_directory.rs -Raw
$profile=[regex]::Replace($profile,'(?ms)^    /// Pins a window.*?^    \}\r?\n','')
$profile=$profile.Substring(0,$profile.IndexOf('#[cfg(test)]'))
$h+="`nmod profile_directory {`n$profile`n}`n"
$h+="`nuse model_runtime::{ApiKey,ProviderId,model_credentials::CredentialStore};`n"
$job=Get-Content apps/editor-native/src/model_job.rs -Raw
$h+="`nuse profile_directory::{ProfileDirectory,ProfileArea};`n"
$h+=Section $job 'pub(crate) fn load_saved_key(' 'pub(crate) fn remember_key('
$h | Set-Content -Encoding utf8 "$o/harness.rs"
$e=Externs @{serde='21c366d62cca81bb';serde_json='e93abb2f7cb82c9c';zeroize='e121a565f9622809';sha2='f346138fd6db058f';tempfile='c64ae0930e8f03db'}
& $r @a @e --extern "windows=$windows" --edition 2024 --cfg 'feature="model-loopback-tests"' --cfg 'feature="native-isolated-desktop-tests"' --test "$o/harness.rs" -o "$o/g131.exe"
$code=$LASTEXITCODE
} finally {
    Pop-Location
}
exit $code
