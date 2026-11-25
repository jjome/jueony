#requires -Version 7.0
param([Parameter(Mandatory)][string]$Kit, [Parameter(Mandatory)][string]$ScratchDirectory,
    [int[]]$Points = @(), [switch]$CapturePointerLayout, [switch]$RestoreDirection, [switch]$SeedReadOnly,
    [ValidateSet('hwpx','hwp')][string]$SeedFormat = 'hwpx')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$kitDirectory = (Resolve-Path -LiteralPath $Kit).Path
$run = Split-Path -Parent $kitDirectory
$revision = '26b3b61dbb26ee0fde3a89dba96e94f925d26e06'
function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path).Hash.ToLowerInvariant() }
$receipt = Get-Content (Join-Path $run 'build-receipt.json') -Raw | ConvertFrom-Json
$kitReceipt = Get-Content (Join-Path $run 'kit-result.json') -Raw | ConvertFrom-Json
$trusted = $kitReceipt.ManifestSha256
$packageReceipt = Get-Content (Join-Path $run 'package-result.json') -Raw | ConvertFrom-Json
$package = Join-Path $kitDirectory 'package'
if ((Get-Content (Join-Path $run 'source.log') -TotalCount 1) -cne $revision -or
    (Digest (Join-Path $run 'product.tar')) -ne '27097b2015e8999a01758f0b603311bb847ae3e25109504e6eedeae1b271aa72' -or
    $receipt.sourceId -cne '2d33cc40da36477e' -or $receipt.patchCount -ne 256 -or
    $packageReceipt.ManifestSha256 -ne $trusted -or (Digest (Join-Path $package 'package.json')) -ne $trusted -or
    (Resolve-Path -LiteralPath $kitReceipt.Directory).Path -ne $kitDirectory) {
    throw 'Use the exact verified 26b3b61d kit.'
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
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,IntPtr process);
    [StructLayout(LayoutKind.Sequential)] struct Gui {
        public uint size, flags;
        public IntPtr active, focus, capture, menu, moveSize, caret;
        public Rect caretBounds;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint id,ref Gui gui);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFile(string path,uint access,uint sharing,IntPtr security,uint disposition,uint flags,IntPtr template);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern uint GetFinalPathNameByHandle(Microsoft.Win32.SafeHandles.SafeFileHandle file,System.Text.StringBuilder path,uint length,uint flags);
    public static string Canonical(string path) {
        using var handle=CreateFile(path,0,7,IntPtr.Zero,3,0x02000000,IntPtr.Zero);
        var text=new System.Text.StringBuilder(32768);
        uint length=handle.IsInvalid ? 0 : GetFinalPathNameByHandle(handle,text,(uint)text.Capacity,0);
        if (length==0 || length>=text.Capacity) throw new InvalidOperationException("Cannot canonicalize synthetic path.");
        return text.ToString();
    }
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
    static IntPtr Message(IntPtr window,uint message,int w,int l) {
        if (Send(window,message,(UIntPtr)(uint)w,(IntPtr)l,2,1200,out UIntPtr result) == IntPtr.Zero)
            throw new InvalidOperationException("Owned edit message timed out.");
        return (IntPtr)(long)result.ToUInt64();
    }
    static int Position(IntPtr edit,int offset) => Message(edit,0xd6,offset,0).ToInt32();
    public static void SelectReverse(IntPtr dialog) {
        var edit = GetDlgItem(dialog,610);
        int anchor = Position(edit,3), focus = Position(edit,0);
        if (anchor == -1 || focus == -1) throw new InvalidOperationException("Cannot locate field endpoints.");
        anchor += 3 << 16; focus += 3 << 16;
        Message(edit,0x201,1,anchor);
        try { Message(edit,0x200,1,focus); } finally { Message(edit,0x202,0,focus); }
    }
    public static int[] ObserveDirection(IntPtr dialog) {
        var edit = GetDlgItem(dialog,610);
        int span = Message(edit,0xb0,0,0).ToInt32();
        var gui = new Gui { size = (uint)Marshal.SizeOf<Gui>() };
        if (!GetGUIThreadInfo(GetWindowThreadProcessId(edit,IntPtr.Zero),ref gui) || gui.focus != edit || gui.caret != edit)
            throw new InvalidOperationException("The owned read-only EDIT has no observable native caret.");
        return new[] { span & 65535, (span >> 16) & 65535, gui.caretBounds.left, (short)Position(edit,0), (short)Position(edit,3) };
    }
}
'@
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$install = & (Join-Path $kitDirectory 'Install-NativeEditorPortable.ps1') -PackageDirectory $package `
    -ExpectedManifestSha256 $trusted -InstallRoot $scratch
if ($RestoreDirection -or $SeedReadOnly) {
    $workspaceDirectory = (New-Item -ItemType Directory -Path (Join-Path $profile 'Jueony/Workspaces') -Force).FullName
    $workspace = '{"schema":1,"state":{"revision":7,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 누름틀 업무","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[]}]}]}}'
    [IO.File]::WriteAllText((Join-Path $workspaceDirectory 'workspaces.json'),$workspace)
}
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
function Open-Field($Editor,[IntPtr]$Window,[int]$Column) {
    [N016Window]::Click($Window,$Points[2*$Column],$Points[2*$Column+1])
    [JueonyPortableQa.Menu]::Invoke($Window,'캐럿 위치의 누름틀 편집')
    $dialog = Wait-EditorWindow $Editor '표 셀 누름틀 값 보기'
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window -or ![N016Window]::ReadOnly($dialog) -or
        [JueonyPortableQa.Menu]::DialogText($dialog,610) -cne '가😀나') { throw 'Invalid field read view.' }
    $dialog
}
function Cancel-Field($Editor,[IntPtr]$Dialog) {
    [JueonyPortableQa.Menu]::Command($Dialog,2)
    $limit = [DateTime]::UtcNow.AddSeconds(5)
    while ([JueonyPortableQa.Menu]::FindWindow($Editor.Id,'표 셀 누름틀 값 보기') -ne [IntPtr]::Zero) {
        if ([DateTime]::UtcNow -ge $limit) { throw 'Read view did not close on Cancel.' }
        Start-Sleep -Milliseconds 50
    }
}
function Is-Reverse($Coordinates) {
    $Coordinates[0] -eq 0 -and $Coordinates[1] -eq 3 -and $Coordinates[2] -eq $Coordinates[3] -and $Coordinates[2] -ne $Coordinates[4]
}
Convert-Copy $fixture (Join-Path $scratch 'field.hwp')
Convert-Copy (Join-Path $scratch 'field.hwp') (Join-Path $scratch 'field.hwpx')
if ($SeedReadOnly) {
    $path = Join-Path $scratch "field.$SeedFormat"
    $hash = Digest $path
    # field.hwpx is the independently reopened conversion of field.hwp above.
    $roundTrip = Join-Path $scratch 'field.hwpx'
    $owners = @(Owner-Fingerprint $roundTrip | ConvertFrom-Json)
    if (($owners.id -join ',') -cne '10,11') { throw 'Unexpected field IDs after reopening HWP.' }
    $zip = [IO.Compression.ZipFile]::OpenRead($roundTrip)
    try { $xml = Read-Section $zip } finally { $zip.Dispose() }
    $paragraphs = @($xml.DocumentElement.SelectNodes("./*[local-name()='p']"))
    $controls = @($paragraphs[0].SelectNodes("./*[local-name()='run']/*"))
    if (($controls.LocalName -join ',') -ne 'secPr,ctrl,tbl') { throw "Unexpected root anchor controls: $($controls.LocalName -join ',')" }
    $view = (New-Item -ItemType Directory -Path (Join-Path $profile 'Jueony/ViewPreferences') -Force).FullName
    $canonicalFile = [N016Window]::Canonical($path)
    $canonicalView = [N016Window]::Canonical($view)
    $key = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData(
        [byte[]]([BitConverter]::GetBytes([uint64]1) + [Text.Encoding]::Unicode.GetBytes($canonicalFile)))).ToLowerInvariant()
    $leaf = "document-view-$key"
    $scope = [Security.Cryptography.SHA256]::HashData([Text.Encoding]::Unicode.GetBytes("$canonicalView\$leaf.json"))
    $record = [ordered]@{ schema=1; selection=[ordered]@{
        fingerprint=[ordered]@{ scope=@($scope); content=@([Convert]::FromHexString($hash)) };
        section=0; body_paragraph=0; table_control=2; row=0; column=0; cell_paragraph=0;
        field_control=0; field_id=10; start=3; end=13;
        value_fingerprint=@([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes('가😀나')));
        anchor=7; focus=0
    } }
    $destination = Join-Path $view "$leaf.cell-input-field.json"
    $results = foreach ($id in 10,11) {
        $record.selection.field_id = $id
        [IO.File]::WriteAllText($destination,($record | ConvertTo-Json -Depth 6 -Compress))
        [IO.File]::Copy($destination,(Join-Path $scratch "seed-$id.json"))
        $editor = Start-TestProcess $install.EditorExecutable @($path) $scratch
        try {
            $window = Wait-EditorWindow $editor "field.$SeedFormat — Jueony"
            $dialog = Open-Field $editor $window 0
            $direction = [N016Window]::ObserveDirection($dialog)
            Cancel-Field $editor $dialog
            Close-Normally $editor
            [ordered]@{ pid=$editor.Id; fieldId=$id; direction=$direction; reversed=(Is-Reverse $direction); exitCode=$editor.ExitCode }
        } finally { Stop-TestProcess $editor; $editor.Dispose() }
    }
    if ((Digest $path) -ne $hash) { throw 'Input bytes changed.' }
    [ordered]@{ manifest=$trusted; format=$SeedFormat; sourceSha256=$hash; owners=$owners; recordPath=$destination; results=@($results) } |
        ConvertTo-Json -Depth 6 | Tee-Object (Join-Path $scratch 'result.json')
    if (!$results[0].reversed -or $results[1].reversed) { throw 'Seeded read acceptance/rejection was not established.' }
    return
}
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
    $selection = $null
    $restored = $null
    $record = $null
    $writerPid = $null
    $readerPid = $null
    $priorRecordPaths = @()
    if ($RestoreDirection) {
        $priorRecordPaths = @(Get-ChildItem (Join-Path $profile 'Jueony') -Recurse -File -Filter '*.cell-input-field.json' -ErrorAction SilentlyContinue |
            ForEach-Object FullName)
    }
    $editor = Start-TestProcess $install.EditorExecutable @($path) $scratch
    try {
        $window = Wait-EditorWindow $editor "field.$extension — Jueony"
        Start-Sleep -Milliseconds 200
        Save-View $window "$extension-cells.png"
        if ($CapturePointerLayout) { Close-Normally $editor; continue }
        if ($Points.Count -ne 4) { throw 'Pass two client click points from the layout capture.' }
        $columns = if ($RestoreDirection) { 1 } else { 2 }
        $dialogs = @(for ($column=0; $column -lt $columns; $column++) {
            $dialog = Open-Field $editor $window $column
            if ($RestoreDirection) {
                [N016Window]::SelectReverse($dialog)
                $selection = [N016Window]::ObserveDirection($dialog)
            }
            Cancel-Field $editor $dialog
            '0x{0:X}' -f $dialog.ToInt64()
        })
        if (!$RestoreDirection) { Save-TestDocument $window $editor $copy }
        $writerPid = $editor.Id
        Close-Normally $editor
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
    if ($RestoreDirection) {
        $records = @(Get-ChildItem (Join-Path $profile 'Jueony') -Recurse -File -Filter '*.cell-input-field.json' -ErrorAction SilentlyContinue |
            Where-Object FullName -NotIn $priorRecordPaths)
        if ($records.Count -gt 1) { throw 'More than one field record appeared for this document.' }
        $entry = $records | Select-Object -First 1
        $recordHash = $null
        if ($entry) {
            $record = Get-Content -LiteralPath $entry.FullName -Raw | ConvertFrom-Json
            $recordHash = [Convert]::ToHexString([byte[]]$record.selection.fingerprint.content).ToLowerInvariant()
        }
        $reader = Start-TestProcess $install.EditorExecutable @($path) $scratch
        try {
            $readerPid = $reader.Id
            $window = Wait-EditorWindow $reader "field.$extension — Jueony"
            $dialog = Open-Field $reader $window 0
            $restored = [N016Window]::ObserveDirection($dialog)
            Cancel-Field $reader $dialog
            Close-Normally $reader
        } finally { Stop-TestProcess $reader; $reader.Dispose() }
        if ((Digest $path) -ne $inputHash) { throw 'Input bytes changed.' }
        [ordered]@{ format=$extension; writerPid=$writerPid; readerPid=$readerPid; sourceSha256=$inputHash;
            selection=$selection; restored=$restored; record=$record; recordDocumentSha256=$recordHash;
            passed=((Is-Reverse $selection) -and (Is-Reverse $restored) -and $null -ne $record -and
                $recordHash -eq $inputHash -and $record.selection.anchor -eq 7 -and $record.selection.focus -eq 0 -and $record.selection.field_id -eq 10);
            normalExitCodes=@(0,0) }
        continue
    }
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
if ($RestoreDirection -and @($results | Where-Object { !$_.passed }).Count) {
    throw 'At least one installed format did not publish and restore the reversed selection.'
}
