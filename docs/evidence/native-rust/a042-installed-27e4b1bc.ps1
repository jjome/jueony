#requires -Version 7.0
param([Parameter(Mandatory)][string]$InstalledManifest)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = (Resolve-Path "$PSScriptRoot/../../..").Path
foreach ($item in @(
    @{ file = 'scripts/test-native-editor-portable-install.ps1'; names = 'Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument' },
    @{ file = 'scripts/Verify-NativeInstalledEdits.ps1'; names = 'Use-Document','Get-InspectionCopy' }
)) {
    $ast = [scriptblock]::Create((Get-Content "$root/$($item.file)" -Raw)).Ast
    foreach ($name in $item.names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name}, $true)
        if (!$node) { throw "Missing verification helper $name" }
        . ([scriptblock]::Create($node.Extent.Text))
    }
}

$profile = Get-EffectiveLocalAppData
if ((Split-Path $profile -Leaf) -notmatch '^#!sandbox[.][{][0-9a-f-]+[}]$' -or
    (Test-Path (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder is required.'
}
$scratch = (New-Item -ItemType Directory (Join-Path $env:TEMP ('a042-' + [guid]::NewGuid().ToString('N')))).FullName
"scratch=$scratch"
$installed = Get-Content -LiteralPath $InstalledManifest -Raw | ConvertFrom-Json
if ($installed.product -ne '27e4b1bc395f93d413b954927884db9b7e19ce8e' -or $installed.engine -ne '2d33cc40da36477e' -or $installed.patchCount -ne 256) {
    throw 'Unexpected installed manifest.'
}
$exe = Join-Path $installed.install 'jueony-editor-native.exe'
$cli = Join-Path $installed.install 'jueony-doc.exe'
foreach ($entry in $installed.sha256.PSObject.Properties) {
    $actual = (Get-FileHash (Join-Path $installed.install $entry.Name)).Hash
    if ($actual -ne $entry.Value) { throw "Installed digest differs for $($entry.Name)" }
    "$($entry.Name)=$actual"
}

Initialize-TestMenu
$label = '구역 기본 탭 간격'
function Open-Tabs($process, [IntPtr]$window, [string]$expected) {
    $id = [JueonyPortableQa.Menu]::CommandId($window, $label)
    if ($id -eq [uint32]::MaxValue -or ![JueonyPortableQa.Menu]::IsCommandEnabled($window, $id)) {
        throw 'Installed section default tabs menu is unavailable.'
    }
    [JueonyPortableQa.Menu]::Invoke($window, $label)
    $dialog = Wait-EditorWindow $process $label
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $window) { throw 'Wrong dialog owner.' }
    $value = [JueonyPortableQa.Menu]::DialogText($dialog, 610)
    if ($value -cne $expected) { throw "Expected dialog value $expected; got $value." }
    $dialog
}

function Close-Tabs($process, [IntPtr]$dialog, [uint32]$command) {
    [JueonyPortableQa.Menu]::Command($dialog, $command)
    $end = [DateTime]::UtcNow.AddSeconds(5)
    while ([JueonyPortableQa.Menu]::FindWindow($process.Id, $label) -ne [IntPtr]::Zero) {
        if ([DateTime]::UtcNow -ge $end) { throw 'Dialog did not close.' }
        Start-Sleep -Milliseconds 50
    }
}

function Read-Part($zip, [string]$name) {
    $reader = [IO.StreamReader]::new($zip.GetEntry($name).Open())
    try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
}

function Read-Tabs([string]$path) {
    $zip = [IO.Compression.ZipFile]::OpenRead((Get-InspectionCopy $path))
    try {
        $header = Read-Part $zip 'Contents/header.xml'
        $parts = foreach ($index in 0,1) {
            $section = Read-Part $zip "Contents/section$index.xml"
            $owner = $section.SelectSingleNode('//*[local-name()="secPr"]')
            $paragraph = $section.SelectSingleNode('//*[local-name()="p"]')
            $shapeId = $paragraph.GetAttribute('paraPrIDRef')
            $shape = $header.SelectSingleNode("//*[local-name()='paraPr' and @id='$shapeId']")
            $tabId = $shape.GetAttribute('tabPrIDRef')
            $tab = $header.SelectSingleNode("//*[local-name()='tabPr' and @id='$tabId']")
            $stop = $tab.SelectSingleNode("./*[local-name()='tabItem'] | .//*[local-name()='default']/*[local-name()='tabItem']")
            if (!$stop -or $stop.GetAttribute('type') -ne 'LEFT') { throw "Missing explicit paragraph stop in section $index." }
            [pscustomobject]@{ spacing = [int]$owner.GetAttribute('tabStopVal'); position = [uint32]$stop.GetAttribute('pos'); leader = $stop.GetAttribute('leader'); text = $paragraph.InnerText }
        }
        return ,@($parts)
    } finally { $zip.Dispose() }
}

$hwpx = Join-Path $scratch 'source.hwpx'
$seed = "$root/apps/editor-native/tests/fixtures/section-default-tabs.hwpx"
Copy-Item -LiteralPath $seed -Destination $hwpx
$archive = [IO.Compression.ZipFile]::Open($hwpx, [IO.Compression.ZipArchiveMode]::Update)
try {
    $name = 'Contents/header.xml'
    $entry = $archive.GetEntry($name)
    $reader = [IO.StreamReader]::new($entry.Open())
    try { $header = $reader.ReadToEnd() } finally { $reader.Dispose() }
    $before = '<hh:tabPr id="0" autoTabLeft="0" autoTabRight="0"/>'
    $after = '<hh:tabPr id="0" autoTabLeft="0" autoTabRight="0"><hh:tabItem pos="20000" type="LEFT" leader="NONE"/></hh:tabPr>'
    if ([regex]::Matches($header, [regex]::Escape($before)).Count -ne 1) { throw 'Unexpected tab fixture.' }
    $entry.Delete()
    $writer = [IO.StreamWriter]::new($archive.CreateEntry($name).Open())
    try { $writer.Write($header.Replace($before, $after)) } finally { $writer.Dispose() }
} finally { $archive.Dispose() }

$failures = @()
foreach ($extension in 'hwpx','hwp') {
    $stage = 'source'
    try {
        $path = Join-Path $scratch "source.$extension"
        if ($extension -eq 'hwp') {
            & $cli convert $hwpx $path
            if ($LASTEXITCODE -or !(Test-Path $path)) { throw 'HWP fixture conversion failed.' }
        }
        $sourceSha = (Get-FileHash $path).Hash
        $source = Read-Tabs $path
        if ($source[0].spacing -ne 4000) { throw 'Unexpected initial section spacing.' }
        $approved = Join-Path $scratch "approved.$extension"
        $undone = Join-Path $scratch "undone.$extension"
        $stage = 'installed menu, cancel, apply and save'
        Use-Document $path {
            param($process, $window)
            $dialog = Open-Tabs $process $window '4000'
            if (![JueonyPortableQa.Menu]::SetDialogText($dialog, 610, '6500')) { throw 'Cannot enter 6500.' }
            Close-Tabs $process $dialog 2
            $dialog = Open-Tabs $process $window '4000'
            if (![JueonyPortableQa.Menu]::SetDialogText($dialog, 610, '6500')) { throw 'Cannot enter 6500.' }
            Close-Tabs $process $dialog 1
            Close-Tabs $process (Open-Tabs $process $window '6500') 2
            Save-TestDocument $window $process $approved
            [JueonyPortableQa.Menu]::Invoke($window, '실행 취소')
            Close-Tabs $process (Open-Tabs $process $window '4000') 2
            [JueonyPortableQa.Menu]::Invoke($window, '실행 취소')
            Close-Tabs $process (Open-Tabs $process $window '4000') 2
            Save-TestDocument $window $process $undone
        }
        if ((Get-FileHash $path).Hash -ne $sourceSha) { throw 'Source bytes changed.' }
        $stage = 'installed reopen and section readback'
        foreach ($case in @(@{ path = $approved; value = 6500 }, @{ path = $undone; value = 4000 })) {
            $copySha = (Get-FileHash $case.path).Hash
            Use-Document $case.path {
                param($process, $window)
                Close-Tabs $process (Open-Tabs $process $window ([string]$case.value)) 2
            }
            $result = Read-Tabs $case.path
            $expected = @($source[0].psobject.Copy(), $source[1])
            $expected[0].spacing = $case.value
            if (($result | ConvertTo-Json -Compress) -cne ($expected | ConvertTo-Json -Compress)) {
                throw "Readback differs in $($case.path): actual=$($result | ConvertTo-Json -Compress), expected=$($expected | ConvertTo-Json -Compress)."
            }
            if ((Get-FileHash $case.path).Hash -ne $copySha) { throw 'Reopened copy changed.' }
            "$extension saved=$($case.value) sha256=$copySha neighbor=$($result[1].spacing) explicit=$($result[0].position),$($result[1].position)"
        }
        "$extension PASS source=$sourceSha"
    } catch {
        $failures += $extension
        "$extension FAIL [$stage] $($_.Exception.Message)"
    }
}
if ($failures.Count) { throw "Installed A042 failed: $($failures -join ', ')" }
