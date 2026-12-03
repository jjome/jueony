#requires -Version 7.0
# Synthetic regression for the N045 endpoint audit, the declaration generator and the
# -IncludeInstitutionTools kit path. Header-only PE fixtures carry the host text under test.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ScratchDirectory)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The offline endpoint regression test targets Windows.' }

$repo = Split-Path -Parent $PSScriptRoot
$packager = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$builder = Join-Path $PSScriptRoot 'New-NativeEditorOfflineKit.ps1'
$declare = Join-Path $PSScriptRoot 'New-NativeEditorInstitutionDeclaration.ps1'
$endpointAudit = Join-Path $PSScriptRoot 'Test-NativeEditorOfflineEndpoints.ps1'
$scratch = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($ScratchDirectory)
if (Test-Path -LiteralPath $scratch) { throw "Choose a new scratch directory: $scratch" }
$null = New-Item -Path $scratch -ItemType Directory

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Write-TestPe([string]$Path, [int]$Subsystem, [string]$Embedded = '') {
    # A header fixture followed by the text under test. The package validator reads headers only.
    $bytes = [byte[]]::new(512)
    $stream = [IO.MemoryStream]::new($bytes)
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $writer.Write([uint16]0x5a4d)
        $stream.Position = 60
        $writer.Write([uint32]64)
        $writer.Write([uint32]0x4550)
        $writer.Write([uint16]0x8664)
        $writer.Write([uint16]1)
        $stream.Position += 12
        $writer.Write([uint16]112)
        $writer.Write([uint16]0x0002)
        $writer.Write([uint16]0x020b)
        $stream.Position += 66
        $writer.Write([uint16]$Subsystem)
    } finally { $writer.Dispose() }
    [IO.File]::WriteAllBytes($Path, [byte[]]($bytes + [Text.Encoding]::ASCII.GetBytes($Embedded)))
}

# Put one host in a raw resource section, one across its end, and one in a WIN_CERTIFICATE payload.
# The second executable declares overlapping ranges to exercise conservative reporting.
function Write-EvidencePe([string]$Path, [string]$HostName, [switch]$Overlap) {
    $bytes = [byte[]]::new(1536)
    [Array]::Copy([IO.File]::ReadAllBytes($Path),$bytes,512)
    $stream = [IO.MemoryStream]::new($bytes)
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $stream.Position = 84; $writer.Write([uint16]240)
        $stream.Position = 148; $writer.Write([uint32]512)
        $stream.Position = 196; $writer.Write([uint32]16)
        $stream.Position = 232; $writer.Write([uint32]$(if ($Overlap) { 768 } else { 1280 })); $writer.Write([uint32]256)
        $stream.Position = 328; $writer.Write([Text.Encoding]::ASCII.GetBytes('.rsrc'))
        $stream.Position = 344; $writer.Write([uint32]512); $writer.Write([uint32]512)
        $stream.Position = 560; $writer.Write([Text.Encoding]::ASCII.GetBytes("https://$HostName/in-resource"))
        $stream.Position = 1012; $writer.Write([Text.Encoding]::ASCII.GetBytes("https://$HostName/crosses-boundary"))
        $stream.Position = if ($Overlap) { 768 } else { 1280 }
        $writer.Write([uint32]256); $writer.Write([uint16]0x200); $writer.Write([uint16]2)
        $writer.Write([Text.Encoding]::Unicode.GetBytes("https%3A%2F%2F$HostName/in-certificate"))
    } finally { $writer.Dispose() }
    [IO.File]::WriteAllBytes($Path,$bytes)
}

function New-SyntheticPackage([string]$Name, [string]$Embedded, [string]$EvidenceHost) {
    $base = (New-Item -Path (Join-Path $scratch $Name) -ItemType Directory).FullName
    $release = Join-Path $base 'release'
    $engine = Join-Path $base 'prepared-engine'
    $svg = Join-Path $engine 'vendor/svg2pdf'
    $null = New-Item -Path $release, $svg -ItemType Directory -Force
    Write-TestPe (Join-Path $release 'jueony-editor-native.exe') 2 $Embedded
    Write-TestPe (Join-Path $release 'jueony-doc.exe') 3
    if ($EvidenceHost) {
        Write-EvidencePe (Join-Path $release 'jueony-editor-native.exe') $EvidenceHost
        Write-EvidencePe (Join-Path $release 'jueony-doc.exe') $EvidenceHost -Overlap
    }
    $rustLicense = Join-Path $base 'rust-copyright.html'
    'Synthetic Rust notice' | Set-Content -LiteralPath $rustLicense
    foreach ($file in 'LICENSE', 'THIRD_PARTY_LICENSES.md') { "Synthetic engine $file" | Set-Content -LiteralPath (Join-Path $engine $file) }
    foreach ($file in 'LICENSE-APACHE', 'LICENSE-MIT', 'NOTICE') { "Synthetic svg2pdf $file" | Set-Content -LiteralPath (Join-Path $svg $file) }
    $engineManifest = Join-Path $engine '.jueony-prepared.json'
    [ordered]@{
        patches = @([ordered]@{ name = 'test.patch'; sha256 = '3' * 64 })
        baseCommit = '1' * 40
        sourceId = '2' * 16
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $engineManifest
    $receipt = Join-Path $base 'release-build.json'
    [ordered]@{
        action = 'build'; component = 'editor'; profile = 'release'; target = 'x86_64-pc-windows-gnu'
        engineCommit = '1' * 40; sourceId = '2' * 16; patchCount = 1
        sourceManifestSha256 = Get-Sha256 $engineManifest
        cargoLockSha256 = Get-Sha256 (Join-Path $repo 'apps/editor-native/Cargo.lock')
    } | ConvertTo-Json | Set-Content -LiteralPath $receipt
    return & $packager -ReleaseDirectory $release -EngineDirectory $engine -BuildEvidence $receipt `
        -RustCopyright $rustLicense -Version '0.1.0-test.1' -IncludeCommandLine -OutputDirectory (Join-Path $base 'package')
}

function New-Policy([string]$Name, [object[]]$Rules) {
    $path = Join-Path $scratch "$Name.policy.json"
    [ordered]@{ version = 1; rules = @($Rules) } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $path -Encoding utf8NoBOM
    return $path
}

function New-Kit($Package, [string]$Name, [string]$Policy, [string[]]$ServiceUrl = @(), [string[]]$ReferenceUrl = @(),
    [string[]]$Acknowledged = @(), [switch]$WithoutTools, [string]$EndpointReportPath) {
    $declaration = Join-Path $scratch "$Name.declaration.json"
    $declareOptions = @{
        PackageDirectory = $Package.Directory; ExpectedManifestSha256 = $Package.ManifestSha256
        OutputPath = $declaration; ServiceUrl = $ServiceUrl; ReferenceUrl = $ReferenceUrl
    }
    $kitOptions = @{
        PackageDirectory = $Package.Directory; ExpectedManifestSha256 = $Package.ManifestSha256
        OutputDirectory = Join-Path $scratch "$Name.kit"; InstitutionDeclaration = $declaration
    }
    if ($Policy) { $declareOptions.InstitutionPolicyPath = $Policy; $kitOptions.InstitutionPolicyPath = $Policy }
    if (!$WithoutTools) {
        $declareOptions.IncludeInstitutionTools = $true
        $kitOptions.IncludeInstitutionTools = $true
        $kitOptions.AcknowledgedEndpointId = $Acknowledged
        if ($EndpointReportPath) { $kitOptions.EndpointReportPath = $EndpointReportPath }
    }
    $declared = & $declare @declareOptions
    $kitOptions.ExpectedInstitutionDeclarationSha256 = $declared.Sha256
    $kit = & $builder @kitOptions
    return [pscustomobject]@{ Kit = $kit; Declaration = $declaration; Sha256 = $declared.Sha256 }
}

function Assert-KitRejected([scriptblock]$Action, [string]$Expected, [string]$Name) {
    try { $null = & $Action }
    catch {
        if (!$_.Exception.Message.Contains($Expected)) { throw }
        if (Test-Path -LiteralPath (Join-Path $scratch "$Name.kit")) { throw "A rejected kit was published: $Name" }
        if (@(Get-ChildItem -LiteralPath $scratch -Force -Filter '.jueony-kit-*').Count) { throw "A rejected kit left its stage: $Name" }
        "PASS $Name rejected: $Expected"
        return
    }
    throw "Expected rejection for ${Name}: $Expected"
}

# Exercise the same verdict used by the installed-kit verifier without changing a network interface.
$offlineRun = Join-Path $PSScriptRoot 'Test-NativeEditorOfflineRun.ps1'
$ast = [scriptblock]::Create((Get-Content -LiteralPath $offlineRun -Raw)).Ast
$assessment = $ast.Find({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
    $node.Name -ceq 'Get-RunNetworkAssessment' }, $true)
if (!$assessment) { throw 'Missing offline run network assessment.' }
. ([scriptblock]::Create($assessment.Extent.Text))
$down = @{ observedUtc = '00:00'; networkAvailable = $false; nonLoopbackInterfacesUp = @() }
$link = @{ observedUtc = '00:01'; networkAvailable = $false; nonLoopbackInterfacesUp = @('test-link') }
$up = @{ observedUtc = '00:02'; networkAvailable = $true; nonLoopbackInterfacesUp = @() }
$disconnected = Get-RunNetworkAssessment @($down, $down) $true
$reconnected = Get-RunNetworkAssessment @($down, $up) $true
$transient = Get-RunNetworkAssessment @($down, $link, $down) $true
$observe = Get-RunNetworkAssessment @($down, $link, $down) $false
if (!$disconnected.passed -or $disconnected.assurance -cne 'no-network-interface-up' -or
    $reconnected.passed -or $reconnected.firstNetworkPresentUtc -cne $up.observedUtc -or
    $transient.passed -or $transient.samples -ne 3 -or $transient.firstNetworkPresentUtc -cne $link.observedUtc -or
    !$observe.passed -or $observe.assurance -cne 'network-presence-observed') {
    throw 'Network observations did not distinguish strict offline evidence from an online observation.'
}
'PASS required offline evidence uses every network sample.'

$verdict = $ast.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
    $node.Name -ceq 'Get-OfflineRunStatus' }, $true)
. ([scriptblock]::Create($verdict.Extent.Text))
$pass = @{ name = 'cli-help'; status = 'PASS' }
$skip = @{ name = 'gui'; status = 'NOT_RUN' }
$missing = @{ name = 'gui-no-remote-peer-hwp'; status = 'UNVERIFIED' }
$fail = @{ name = 'required-offline-network'; status = 'FAIL' }
if ((Get-OfflineRunStatus @($pass)) -cne 'OFFLINE_RUN_PASS' -or
    (Get-OfflineRunStatus @($pass, $skip)) -cne 'OFFLINE_RUN_PARTIAL' -or
    (Get-OfflineRunStatus @($pass, $missing)) -cne 'OFFLINE_RUN_PARTIAL' -or
    (Get-OfflineRunStatus @($skip, $fail)) -cne 'OFFLINE_RUN_FAIL') {
    throw 'A skipped or unobserved check cannot be reported as a full offline run.'
}
'PASS offline result reflects skipped or incomplete checks and gives failures precedence.'

# Use the same reader with a synthetic local CIM provider; these cases never inspect the host's connections.
& {
    foreach ($name in 'Get-ProcessTreeIds', 'Get-EditorPeerSample', 'Get-EditorPeerAssessment') {
        $fn = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name }, $true)
        . ([scriptblock]::Create($fn.Extent.Text))
    }
    function Get-CimInstance {
        [CmdletBinding()]
        param($ClassName, $Namespace, $Property, $Filter)
        if ($ClassName -eq 'Win32_Process') {
            if ($scenario -eq 'tree-denied') { throw [UnauthorizedAccessException]::new('denied') }
            return @(@{ ProcessId = 101; ParentProcessId = 1 }, @{ ProcessId = 102; ParentProcessId = 101 })
        }
        if ($ClassName -ne 'MSFT_NetTCPConnection' -or $Namespace -ne 'root/StandardCimv2') { throw 'Unexpected CIM query.' }
        if ($scenario -eq 'tree-denied') {
            if ($Filter -ne 'OwningProcess = 101') { throw 'Expected a root-only query.' }
            return
        }
        if ($Filter -ne 'OwningProcess = 101 OR OwningProcess = 102') { throw 'Expected editor and child processes.' }
        if ($scenario -eq 'tcp-denied') { throw [UnauthorizedAccessException]::new('denied') }
        if ($scenario -eq 'remote') { return @{ State = 5; RemoteAddress = '192.0.2.1'; RemotePort = 443 } }
        # Successful enumeration with no matches returns no rows on the direct CIM query.
    }
    $scenario = 'empty'
    $empty = Get-EditorPeerSample 101
    if ((Get-EditorPeerAssessment @($empty) $true).status -cne 'PASS') { throw 'A successful empty TCP query must pass.' }
    foreach ($scenario in 'tree-denied', 'tcp-denied') {
        $missing = Get-EditorPeerSample 101
        $stage = if ($scenario -eq 'tree-denied') { 'process-tree' } else { 'tcp-table' }
        if ($missing.errors.Count -ne 1 -or $missing.errors[0] -notlike "$stage/*" -or
                (Get-EditorPeerAssessment @($empty, $missing) $true).status -cne 'FAIL' -or
                (Get-EditorPeerAssessment @($empty, $missing) $false).status -cne 'UNVERIFIED') {
            throw "An unavailable $stage must be recorded separately from no connections."
        }
    }
    $scenario = 'remote'
    $found = Get-EditorPeerAssessment @($missing, (Get-EditorPeerSample 101)) $false
    if ($found.status -cne 'FAIL' -or $found.remotePeers -cnotcontains '192.0.2.1:443' -or
            (Get-EditorPeerAssessment @() $true).status -cne 'FAIL') { throw 'Incorrect positive or missing-sample result.' }
}
'PASS GUI TCP evidence distinguishes no connections, incomplete observation and a remote peer.'

$openAi = 'https://api.openai.com/v1/responses'
$openAiRule = @{ provider = 'open_ai'; model = 'synthetic'; destination = $openAi; uploads = @('prompt') }

# A. No embedded network name: the kit carries the tools and the rule data is skipped by hash.
$plain = New-SyntheticPackage 'plain' ''
$a = New-Kit $plain 'a-plain' $null
$result = & $endpointAudit -KitDirectory $a.Kit.Directory -Declaration $a.Declaration -ExpectedDeclarationSha256 $a.Sha256
if ($result.Status -cne 'OfflineEndpointsVerified' -or $result.Failures.Count -or
    $result.SkippedClassificationCopies -cnotcontains 'native-offline/endpoint-classification.json' -or
    @($result.Endpoints | Where-Object { $_.embeddedInPayload }).Count -or !$a.Kit.InstitutionLauncher -or
    !(Test-Path -LiteralPath $a.Kit.InstitutionLauncher)) { throw 'Unexpected result for a kit without endpoints.' }
'PASS kit with institution tools and no embedded endpoint verified.'

# B. An embedded model endpoint needs a managed policy.
$model = New-SyntheticPackage 'model' "api.openai.com/v1/responses"
Assert-KitRejected { New-Kit $model 'b-unmanaged' $null } 'Embedded model endpoint has no managed institution policy: openai-responses' 'b-unmanaged'
Assert-KitRejected { New-Kit $model 'b-model-acknowledgement' $null -Acknowledged @('openai-responses') } `
    'Embedded model endpoint has no managed institution policy: openai-responses' 'b-model-acknowledgement'
$b = New-Kit $model 'b-inventory' $null -WithoutTools
$inventory = & $endpointAudit -KitDirectory $b.Kit.Directory -Declaration $b.Declaration -ExpectedDeclarationSha256 $b.Sha256 -InventoryOnly
if ($inventory.Status -cne 'InventoryOnly' -or $inventory.Failures.Count -ne 1 -or
    ($inventory.Endpoints | Where-Object { $_.id -ceq 'openai-responses' }).state -cne 'UNMANAGED') { throw 'Unexpected inventory result.' }
'PASS inventory mode reported the unmanaged endpoint without throwing.'

# C. A deny-all policy governs the embedded endpoint.
$c = New-Kit $model 'c-deny-all' (New-Policy 'c-deny-all' @())
$result = & $endpointAudit -KitDirectory $c.Kit.Directory -Declaration $c.Declaration -ExpectedDeclarationSha256 $c.Sha256
if (!$result.Policy.deniesAll -or ($result.Endpoints | Where-Object { $_.id -ceq 'openai-responses' }).state -cne 'denied-by-policy') {
    throw 'Unexpected deny-all result.'
}
'PASS deny-all policy governs the embedded endpoint.'

# D. An allowed rule needs the exact product destination, declared as a service URL.
$d = New-Kit $model 'd-allowed' (New-Policy 'd-allowed' @($openAiRule)) -ServiceUrl @($openAi)
$result = & $endpointAudit -KitDirectory $d.Kit.Directory -Declaration $d.Declaration -ExpectedDeclarationSha256 $d.Sha256
if ($result.Policy.rules.Count -ne 1 -or ($result.Endpoints | Where-Object { $_.id -ceq 'openai-responses' }).state -cne 'allowed-by-policy') {
    throw 'Unexpected allowed-rule result.'
}
'PASS exact allowed destination verified.'

# E. A destination the product would not address is rejected even when declaration and policy agree.
$other = 'https://api.openai.com/v1/other'
$wrongRule = @{ provider = 'open_ai'; model = 'synthetic'; destination = $other; uploads = @('prompt') }
Assert-KitRejected { New-Kit $model 'e-wrong-path' (New-Policy 'e-wrong-path' @($wrongRule)) -ServiceUrl @($other) } `
    'A declared service URL is not an endpoint of this product' 'e-wrong-path'
$badModel = @{ provider = 'hyper_clova'; model = 'HCX-000'; destination = 'https://clovastudio.stream.ntruss.com/v3/chat-completions/HCX-000'; uploads = @('prompt') }
Assert-KitRejected { New-Kit $model 'e-bad-model' (New-Policy 'e-bad-model' @($badModel)) -ServiceUrl @($badModel.destination) } `
    'is not an endpoint of this product' 'e-bad-model'

# F. An unclassified host fails closed.
$unknownHost = 'telemetry.unknown-vendor.example'
$unknown = New-SyntheticPackage 'unknown' '' -EvidenceHost $unknownHost
$rejection = Join-Path $scratch 'rejected-endpoints.json'
Assert-KitRejected { New-Kit $unknown 'f-unknown' (New-Policy 'f-unknown' @()) -EndpointReportPath $rejection } 'Unclassified host: telemetry.unknown-vendor.example' 'f-unknown'
$report = Get-Content -LiteralPath $rejection -Raw | ConvertFrom-Json
$rows = @($report.UnknownHostEvidence | Where-Object { $_.file -ceq 'package/jueony-editor-native.exe' -and $_.host -ceq $unknownHost })
$binary = Join-Path $unknown.Directory 'jueony-editor-native.exe'
if ($report.Status -cne 'OfflineEndpointsRejected' -or $rows.Count -ne 1 -or $rows[0].count -ne 3 -or
    $rows[0].locations.Count -ne 3 -or $rows[0].sha256 -cne (Get-Sha256 $binary)) { throw 'Incomplete rejected kit evidence.' }
$bytes = [IO.File]::ReadAllBytes($binary)
foreach ($location in $rows[0].locations) {
    $wide = $location.encoding -ceq 'utf16le'
    $encoding = if ($wide) { [Text.Encoding]::Unicode } else { [Text.Encoding]::ASCII }
    if ($location.percentEncodedScheme -ne $wide -or $encoding.GetString($bytes,$location.byteOffset,$location.byteLength) -cne $unknownHost) {
        throw 'The reported location does not identify the rejected host in the original bytes.'
    }
    $property = $location.PSObject.Properties['peRegion']
    $expectedRegion = switch ($location.byteOffset) {
        568 { '.rsrc' }
        1020 { $null }
        1316 { 'certificate-table' }
        default { throw 'Unexpected synthetic occurrence offset.' }
    }
    if (($null -ne $expectedRegion) -ne ($null -ne $property) -or ($property -and $property.Value -cne $expectedRegion)) {
        throw 'PE region did not match the complete occurrence in the fixture.'
    }
}
$overlap = @($report.UnknownHostEvidence | Where-Object { $_.file -ceq 'package/jueony-doc.exe' -and $_.host -ceq $unknownHost })
if ($overlap.Count -ne 1 -or $overlap[0].locations.Count -ne 3 -or
    @($overlap[0].locations | Where-Object { $_.PSObject.Properties['peRegion'] }).Count) {
    throw 'Overlapping PE tables must keep every location unclassified without a region hint.'
}

# G. Reference and loopback names pass and are reported by class.
$reference = New-SyntheticPackage 'reference' "http://www.w3.org/2000/svg`0http://127.0.0.1:8080/v1/chat/completions`0https://Content-Type"
$g = New-Kit $reference 'g-reference' $null
$result = & $endpointAudit -KitDirectory $g.Kit.Directory -Declaration $g.Declaration -ExpectedDeclarationSha256 $g.Sha256
if (($result.Hosts | Where-Object { $_.host -ceq 'www.w3.org' }).class -cne 'reference' -or
    ($result.Hosts | Where-Object { $_.host -ceq '127.0.0.1' }).class -cne 'loopback' -or $result.NonHostSchemeFragmentCount -lt 1) {
    throw 'Unexpected reference classification.'
}
'PASS reference, loopback and non-host fragments classified.'

# H. An endpoint outside the policy must be declared or acknowledged.
$oauth = New-SyntheticPackage 'oauth' "https://accounts.google.com/o/oauth2/v2/auth?client_id="
Assert-KitRejected { New-Kit $oauth 'h-undeclared' (New-Policy 'h-undeclared' @()) } `
    'neither declared nor acknowledged: google-desktop-oauth-authorize' 'h-undeclared'
$h = New-Kit $oauth 'h-기관 승인' (New-Policy 'h-acknowledged' @()) -Acknowledged @('google-desktop-oauth-authorize')
if (!(Test-Path -LiteralPath $h.Kit.Directory)) { throw 'The acknowledged kit was not published.' }
'PASS endpoint outside the policy required an explicit acknowledgement.'

$installRoot = (New-Item -ItemType Directory -Path (Join-Path $scratch '검증 설치 폴더')).FullName
$shortcut = Join-Path $scratch '기관 편집기.lnk'
$options = @{
    Declaration=$h.Declaration;ExpectedDeclarationSha256=$h.Sha256;InstallRoot=$installRoot
    AcknowledgedEndpointId=@('google-desktop-oauth-authorize');CreateShortcutAt=$shortcut
}
$created = & $h.Kit.InstitutionLauncher @options
$saved = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$expectedArgs = '-NoProfile -NonInteractive -File "{0}" -Declaration "{1}" -ExpectedDeclarationSha256 {2} -InstallRoot "{3}" -ShortcutEndpointIds google-desktop-oauth-authorize' -f
    $h.Kit.InstitutionLauncher, $h.Declaration, $h.Sha256.ToLowerInvariant(), $installRoot
if ($created.Status -cne 'InstitutionShortcutCreated' -or $saved.TargetPath -ine (Join-Path $PSHOME 'pwsh.exe') -or
    $saved.Arguments -cne $expectedArgs -or $saved.WorkingDirectory -ine $h.Kit.Directory) {
    throw 'The shell link did not preserve the approved target, paths, digest and endpoint ID.'
}
$start = [Diagnostics.ProcessStartInfo]::new($saved.TargetPath, ($saved.Arguments + ' -CheckOnly'))
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.WorkingDirectory = $saved.WorkingDirectory
$child = [Diagnostics.Process]::Start($start)
try {
    $output = $child.StandardOutput.ReadToEnd()
    $child.WaitForExit()
    if ($child.ExitCode -ne 0 -or !$output.Contains('InstitutionStartVerified') -or
        @(Get-ChildItem -LiteralPath $installRoot -Force).Count) { throw 'Shortcut preflight failed or published an installation.' }
} finally { $child.Dispose() }
'PASS the saved institution shortcut resolves the approved paths and runs its preflight without installing or launching the editor.'

# I. Adjacent host literals are split only into known hosts.
$adjacent = New-SyntheticPackage 'adjacent' "https://api.openai.comapi.anthropic.com"
$i = New-Kit $adjacent 'i-adjacent' (New-Policy 'i-adjacent' @())
$result = & $endpointAudit -KitDirectory $i.Kit.Directory -Declaration $i.Declaration -ExpectedDeclarationSha256 $i.Sha256
if (@($result.Endpoints | Where-Object { $_.state -ceq 'denied-by-policy' }).Count -ne 2) { throw 'Unexpected adjacent-host result.' }
'PASS adjacent known hosts resolved and governed.'

# J. A product service host cannot hide behind a reference declaration.
Assert-KitRejected { New-Kit $model 'j-reference' (New-Policy 'j-reference' @()) -ReferenceUrl @($openAi) } `
    'A product service host cannot be declared as reference-only' 'j-reference'

foreach ($package in $plain, $model, $unknown, $reference, $oauth, $adjacent) {
    $null = & $packager -VerifyDirectory $package.Directory -ExpectedManifestSha256 $package.ManifestSha256
}
'PASS source packages preserved.'
