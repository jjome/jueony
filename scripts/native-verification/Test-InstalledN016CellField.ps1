#requires -Version 7.0
param([Parameter(Mandatory)][string]$Kit, [Parameter(Mandatory)][string]$ScratchDirectory,
    [int[]]$Points = @(), [switch]$CapturePointerLayout)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$kitDirectory = (Resolve-Path -LiteralPath $Kit).Path
$run = Split-Path -Parent $kitDirectory
$revision = 'a2accde5382a138d81f41c4307088345d85df561'
$trusted = '7d2f0e5cc6a2d8d0025a79f9e06119efc00c5be5d41adf9d686180cf9de8843e'
function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path).Hash.ToLowerInvariant() }
$receipt = Get-Content (Join-Path $run 'build-receipt.json') -Raw | ConvertFrom-Json
$kitReceipt = Get-Content (Join-Path $run 'kit-result.json') -Raw | ConvertFrom-Json
$package = Join-Path $kitDirectory 'package'
if ((Get-Content (Join-Path $run 'source.log') -TotalCount 1) -cne $revision -or
    $receipt.sourceId -cne '2d33cc40da36477e' -or $receipt.patchCount -ne 256 -or
    $kitReceipt.ManifestSha256 -ne $trusted -or (Digest (Join-Path $package 'package.json')) -ne $trusted) {
    throw 'Use the exact verified a2accde5 kit for G110.'
}
$qa = Join-Path $root 'scripts/test-native-editor-portable-install.ps1'
$nodes = [scriptblock]::Create((Get-Content -LiteralPath $qa -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument') {
    $fn = $nodes.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name},$true)
    . ([scriptblock]::Create($fn.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
Add-Type -AssemblyName System.Drawing.Common
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class N016Window {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left,top,right,bottom; }
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window,out Rect rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window,IntPtr target,uint flags);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr window,int id);
    [DllImport("user32.dll", EntryPoint="GetWindowLongW")] static extern int GetWindowLong(IntPtr window,int index);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")]
    static extern IntPtr Send(IntPtr window,uint message,UIntPtr flags,IntPtr point,uint mode,uint ms,out UIntPtr result);
    public static int[] Size(IntPtr hwnd) {
        if (!GetClientRect(hwnd,out Rect r)) throw new InvalidOperationException("Cannot read client geometry.");
        return new[] {r.right,r.bottom};
    }
    public static bool ReadOnly(IntPtr dialog) {
        IntPtr field=GetDlgItem(dialog,610);
        return field != IntPtr.Zero && (GetWindowLong(field,-16) & 0x800) != 0;
    }
    public static void Click(IntPtr hwnd,int x,int y) {
        var point=(IntPtr)((y << 16) | (x & 65535));
        if (Send(hwnd,0x201,(UIntPtr)1,point,2,1200,out _) == IntPtr.Zero ||
            Send(hwnd,0x202,UIntPtr.Zero,point,2,1200,out _) == IntPtr.Zero)
            throw new InvalidOperationException("Owned click timed out.");
    }
}
'@
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$install = & (Join-Path $kitDirectory 'Install-NativeEditorPortable.ps1') -PackageDirectory $package `
    -ExpectedManifestSha256 $trusted -InstallRoot $scratch
$seed = Join-Path $root 'apps/editor-native/tests/fixtures/nested-cell-search.hwpx'
$seedHash = Digest $seed
if ($seedHash -ne '48118d8afbc573274e1bf8e7c2407f233c13d4d024886c33758d66227a257565') { throw 'Unexpected table fixture.' }
$fixture = Join-Path $scratch 'field-seed.hwpx'
[IO.File]::Copy($seed,$fixture)
function Read-Section($Zip) {
    $reader = [IO.StreamReader]::new($Zip.GetEntry('Contents/section0.xml').Open())
    try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
}
function Cells($Xml) {
    $table = $Xml.SelectSingleNode("//*[local-name()='tbl']")
    $table.SelectNodes("./*[local-name()='tr']/*[local-name()='tc']")
}
$zip = [IO.Compression.ZipFile]::Open($fixture,[IO.Compression.ZipArchiveMode]::Update)
try {
    $xml = Read-Section $zip
    $cells = @(Cells $xml)
    if ($cells.Count -ne 3) { throw 'Unexpected fixture root table.' }
    for ($column=0; $column -lt 2; $column++) {
        $id = 10 + $column
        $run = $cells[$column].SelectSingleNode("./*[local-name()='subList']/*[local-name()='p']/*[local-name()='run']")
        $run.InnerXml = '<hp:t>앞</hp:t><hp:ctrl><hp:fieldBegin id="{0}" type="CLICK_HERE" name="시험{0}" editable="1" dirty="1"><hp:parameters cnt="1" name=""><hp:stringParam name="Command">Clickhere:set:44:Direction:wstring:2:입력 HelpState:wstring:0:  </hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl><hp:t>가😀나</hp:t><hp:ctrl><hp:fieldEnd beginIDRef="{0}"/></hp:ctrl><hp:t>뒤</hp:t>' -f $id
    }
    $zip.GetEntry('Contents/section0.xml').Delete()
    $stream = $zip.CreateEntry('Contents/section0.xml').Open()
    try { $xml.Save($stream) } finally { $stream.Dispose() }
} finally { $zip.Dispose() }

function Convert-Copy([string]$Source,[string]$Target) {
    $cli = Start-TestProcess $install.CommandLineExecutable @('convert',$Source,$Target) $scratch -Capture
    try {
        $stdout = $cli.StandardOutput.ReadToEndAsync()
        $stderr = $cli.StandardError.ReadToEndAsync()
        if (!$cli.WaitForExit(10000) -or $cli.ExitCode -ne 0) { throw "Conversion failed: $($stderr.Result)" }
        $null = $stdout.Result
    } finally { Stop-TestProcess $cli; $cli.Dispose() }
}
function Owner-Fingerprint([string]$Path) {
    $zip=[IO.Compression.ZipFile]::OpenRead($Path)
    try { $xml=Read-Section $zip } finally { $zip.Dispose() }
    if (@($xml.SelectNodes("//*[local-name()='tbl']")).Count -ne 1) { throw 'Expected one depth-one table.' }
    $owners = @(foreach ($cell in (Cells $xml)) {
        $field = $cell.SelectSingleNode(".//*[local-name()='fieldBegin']")
        if (!$field) { continue }
        $end = $cell.SelectSingleNode(".//*[local-name()='fieldEnd']")
        $address = $cell.SelectSingleNode("./*[local-name()='cellAddr']")
        if (!$end -or $end.GetAttribute('beginIDRef') -ne $field.GetAttribute('id')) { throw 'Unbound field owner.' }
        [ordered]@{ column = $address.GetAttribute('colAddr'); id = $field.GetAttribute('id');
            text = @($cell.SelectNodes(".//*[local-name()='t']") | ForEach-Object InnerText) -join '' }
    })
    if ($owners.Count -ne 2 -or $owners[0].id -eq $owners[1].id -or $owners[0].column -ne '0' -or
        $owners[1].column -ne '1' -or $owners[0].text -cne '앞가😀나뒤' -or $owners[1].text -cne $owners[0].text) {
        throw 'Two distinct adjacent field owners were not preserved.'
    }
    ConvertTo-Json -InputObject $owners -Compress
}
function Save-View([IntPtr]$Window,[string]$Name) {
    $size = [N016Window]::Size($Window)
    $bmp = [Drawing.Bitmap]::new($size[0],$size[1])
    try {
        $g = [Drawing.Graphics]::FromImage($bmp)
        try {
            $dc = $g.GetHdc()
            try { if (![N016Window]::PrintWindow($Window,$dc,3)) { throw 'Could not capture the owned window.' } }
            finally { $g.ReleaseHdc($dc) }
        } finally { $g.Dispose() }
        $bmp.Save((Join-Path $scratch $Name),[Drawing.Imaging.ImageFormat]::Png)
    } finally { $bmp.Dispose() }
}
function Close-Normally($Editor) {
    if (!$Editor.CloseMainWindow() -or !$Editor.WaitForExit(10000) -or $Editor.ExitCode -ne 0) { throw 'Expected normal exit 0.' }
}
Convert-Copy $fixture (Join-Path $scratch 'field.hwp')
Convert-Copy (Join-Path $scratch 'field.hwp') (Join-Path $scratch 'field.hwpx')
$results = foreach ($extension in 'hwpx','hwp') {
    $path = Join-Path $scratch "field.$extension"
    $inputHash = Digest $path
    $baseline = $path
    if ($extension -eq 'hwp') {
        $baseline = Join-Path $scratch 'hwp-baseline.hwpx'
        Convert-Copy $path $baseline
    }
    $owners = Owner-Fingerprint $baseline
    $copy = Join-Path $scratch "copy.$extension"
    $editor = Start-TestProcess $install.EditorExecutable @($path) $scratch
    try {
        $window = Wait-EditorWindow $editor "field.$extension — Jueony"
        Start-Sleep -Milliseconds 200
        Save-View $window "$extension-cells.png"
        if ($CapturePointerLayout) { Close-Normally $editor; continue }
        if ($Points.Count -ne 4) { throw 'Pass two client click points from the layout capture.' }
        $dialogs = @(for ($column=0; $column -lt 2; $column++) {
            [N016Window]::Click($window,$Points[2*$column],$Points[2*$column+1])
            [JueonyPortableQa.Menu]::Invoke($window,'캐럿 위치의 누름틀 편집')
            $dialog = Wait-EditorWindow $editor '표 셀 누름틀 값 보기'
            if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $window -or ![N016Window]::ReadOnly($dialog) -or
                [JueonyPortableQa.Menu]::DialogText($dialog,610) -cne '가😀나') { throw 'Invalid field read view.' }
            [JueonyPortableQa.Menu]::Command($dialog,2)
            $limit = [DateTime]::UtcNow.AddSeconds(5)
            while ([JueonyPortableQa.Menu]::FindWindow($editor.Id,'표 셀 누름틀 값 보기') -ne [IntPtr]::Zero) {
                if ([DateTime]::UtcNow -ge $limit) { throw 'Read view did not close on Cancel.' }
                Start-Sleep -Milliseconds 50
            }
            '0x{0:X}' -f $dialog.ToInt64()
        })
        Save-TestDocument $window $editor $copy
        Close-Normally $editor
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
    $copyHash = Digest $copy
    $reader = Start-TestProcess $install.EditorExecutable @($copy) $scratch
    try { $null = Wait-EditorWindow $reader "copy.$extension — Jueony"; Close-Normally $reader }
    finally { Stop-TestProcess $reader; $reader.Dispose() }
    $copyXml = $copy
    if ($extension -eq 'hwp') {
        $copyXml = Join-Path $scratch 'hwp-copy.hwpx'
        Convert-Copy $copy $copyXml
    }
    if ((Owner-Fingerprint $copyXml) -cne $owners -or (Digest $path) -ne $inputHash -or
        (Digest $copy) -ne $copyHash -or (Digest $seed) -ne $seedHash) { throw 'Save or reopen changed a field owner or input bytes.' }
    [ordered]@{ format=$extension; window=('0x{0:X}' -f $window.ToInt64()); dialogs=$dialogs; owners=($owners | ConvertFrom-Json);
        sourceSha256=$inputHash; copySha256=$copyHash; normalExitCodes=@(0,0) }
}
[ordered]@{ basis=$revision; manifest=$trusted; points=$Points; results=@($results) } | ConvertTo-Json -Depth 6 |
    Tee-Object (Join-Path $scratch 'result.json')
