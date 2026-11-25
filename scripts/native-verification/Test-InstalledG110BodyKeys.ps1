#requires -Version 7.0
param([Parameter(Mandatory)][string]$Kit, [Parameter(Mandatory)][string]$ScratchDirectory, [switch]$MenuBold,
    [switch]$CapturePointerLayout, [int[]]$Pointer = @())
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$kitDirectory = (Resolve-Path -LiteralPath $Kit).Path
$run = Split-Path -Parent $kitDirectory
$revision = '35d8c0c0268be05586946bdc22305e680172037d'
$trusted = '890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb'
function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path).Hash.ToLowerInvariant() }
$receipt = Get-Content (Join-Path $run 'build-receipt.json') -Raw | ConvertFrom-Json
$kitReceipt = Get-Content (Join-Path $run 'kit-result.json') -Raw | ConvertFrom-Json
$package = Join-Path $kitDirectory 'package'
if ((Get-Content (Join-Path $run 'source.log') -TotalCount 1) -cne $revision -or
    $receipt.sourceId -cne '2d33cc40da36477e' -or $receipt.patchCount -ne 256 -or
    $kitReceipt.ManifestSha256 -ne $trusted -or (Digest (Join-Path $package 'package.json')) -ne $trusted) {
    throw 'Use the exact verified 35d8c0c0 kit for G110.'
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
$keyboard = Get-Content (Join-Path $PSScriptRoot 'Test-InstalledKeyboardNotes.ps1') -Raw
$keyboardType = [regex]::Matches($keyboard,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@") |
    Where-Object { $_.Groups[1].Value.Contains('class OwnedEditorKeys') } | Select-Object -First 1
$chord = @'
    public static void Bold(IntPtr window) {
        Verify(window);
        Key(0x11,false);
        try { Thread.Sleep(80); Verify(window); Key(0x42,false); Thread.Sleep(80); Key(0x42,true); Thread.Sleep(120); }
        finally { Key(0x11,true); }
    }
'@
$typeSource = $keyboardType.Groups[1].Value.TrimEnd()
Add-Type -TypeDefinition ($typeSource.Insert($typeSource.LastIndexOf('}'), $chord + "`n"))
if ($CapturePointerLayout -or $Pointer.Count) {
    Add-Type -AssemblyName System.Drawing.Common
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class G110Pointer {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left, top, right, bottom; }
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr target,int x,int y,int w,int h,IntPtr source,int sx,int sy,uint operation);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")]
    static extern IntPtr Send(IntPtr hwnd, uint message, UIntPtr flags, IntPtr point, uint mode, uint ms, out UIntPtr result);
    public static int[] Size(IntPtr hwnd) {
        if (!GetClientRect(hwnd,out Rect r)) throw new InvalidOperationException("Cannot read client bounds.");
        return new[] {r.right,r.bottom};
    }
    public static bool Capture(IntPtr hwnd,IntPtr target,int width,int height) {
        if (GetForegroundWindow() != hwnd) return false;
        IntPtr source = GetDC(hwnd);
        if (source == IntPtr.Zero) return false;
        try { return BitBlt(target,0,0,width,height,source,0,0,0x00cc0020); }
        finally { ReleaseDC(hwnd,source); }
    }
    static void Mouse(IntPtr hwnd,uint message,uint flags,int x,int y) {
        if (Send(hwnd,message,(UIntPtr)flags,(IntPtr)((y << 16) | (x & 65535)),2,1200,out _) == IntPtr.Zero)
            throw new InvalidOperationException("Owned pointer message timed out.");
    }
    public static void Drag(IntPtr hwnd,int x1,int y1,int x2,int y2) {
        Mouse(hwnd,0x201,1,x1,y1);
        try { Mouse(hwnd,0x200,1,x2,y2); } finally { Mouse(hwnd,0x202,0,x2,y2); }
    }
}
'@
}
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$install = & (Join-Path $kitDirectory 'Install-NativeEditorPortable.ps1') -PackageDirectory $package `
    -ExpectedManifestSha256 $trusted -InstallRoot $scratch

function Close-Editor($Editor) {
    if (!$Editor.CloseMainWindow() -or !$Editor.WaitForExit(10000) -or $Editor.ExitCode -ne 0) {
        throw 'Editor did not exit normally.'
    }
}
function Save-ClientImage([IntPtr]$Window,[string]$Name) {
    $size = [G110Pointer]::Size($Window)
    $bitmap = [Drawing.Bitmap]::new($size[0],$size[1])
    try {
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        try {
            $dc = $graphics.GetHdc()
            try {
                if (![G110Pointer]::Capture($Window,$dc,$size[0],$size[1]) -and
                    ![OwnedEditorKeys]::PrintWindow($Window,$dc,3)) { throw 'Client capture unavailable.' }
            }
            finally { $graphics.ReleaseHdc($dc) }
        } finally { $graphics.Dispose() }
        $bitmap.Save((Join-Path $scratch $Name),[Drawing.Imaging.ImageFormat]::Png)
    } finally { $bitmap.Dispose() }
}
function Convert-Copy([string]$Source,[string]$Target) {
    $cli = Start-TestProcess $install.CommandLineExecutable @('convert',$Source,$Target) $scratch -Capture
    try {
        $stdout = $cli.StandardOutput.ReadToEndAsync()
        $stderr = $cli.StandardError.ReadToEndAsync()
        if (!$cli.WaitForExit(10000) -or $cli.ExitCode -ne 0) { throw "Conversion failed: $($stderr.Result)" }
        $null = $stdout.Result
    } finally { Stop-TestProcess $cli; $cli.Dispose() }
}
function Read-Body([string]$Path) {
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $body = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
        $styles = [IO.StreamReader]::new($zip.GetEntry('Contents/header.xml').Open())
        try { [xml]$section = $body.ReadToEnd(); [xml]$header = $styles.ReadToEnd() }
        finally { $body.Dispose(); $styles.Dispose() }
    } finally { $zip.Dispose() }
    $paragraphs = @($section.DocumentElement.SelectNodes("./*[local-name()='p']"))
    if ($paragraphs.Count -ne 1) { throw 'Expected one ordinary body paragraph.' }
    $shapeById = @{}
    foreach ($shape in $header.SelectNodes("//*[local-name()='charPr']")) {
        $shapeById[$shape.GetAttribute('id')] = $shape
    }
    $text = ''
    $shapes = [Collections.Generic.List[object]]::new()
    foreach ($run in $paragraphs[0].SelectNodes("./*[local-name()='run']")) {
        $runText = @($run.SelectNodes("./*[local-name()='t']") | ForEach-Object InnerText) -join ''
        $text += $runText
        $shape = $shapeById[$run.GetAttribute('charPrIDRef')]
        if ($runText.Length -and !$shape) { throw 'Missing character shape.' }
        if (!$runText.Length) { continue }
        $isBold = $null -ne $shape.SelectSingleNode("./*[local-name()='bold']")
        $otherParts = @($shape.ChildNodes | Where-Object LocalName -CNE 'bold' | ForEach-Object OuterXml) -join ''
        $attributes = @($shape.Attributes | Where-Object LocalName -CNE 'id' | ForEach-Object OuterXml) -join ''
        for ($index = 0; $index -lt $runText.Length; $index++) {
            $shapes.Add(@{ bold = $isBold; others = $attributes + $otherParts })
        }
    }
    [ordered]@{ text = $text; shapes = $shapes; lines = @($paragraphs[0].SelectNodes(".//*[local-name()='lineseg']") |
        ForEach-Object { [int]$_.GetAttribute('textpos') }) }
}

$seedPath = Join-Path $scratch 'original.hwpx'
$seedText = (('가나다라마바사아자차카타파하 ' * 12).TrimEnd())
$editor = Start-TestProcess $install.EditorExecutable @() $scratch
try {
    $window = Wait-EditorWindow $editor 'Jueony'
    [OwnedEditorKeys]::Text($window,$seedText)
    Save-TestDocument $window $editor $seedPath
    Close-Editor $editor
} finally { Stop-TestProcess $editor; $editor.Dispose() }
Convert-Copy $seedPath (Join-Path $scratch 'original.hwp')

$failures = [Collections.Generic.List[string]]::new()
$results = foreach ($extension in 'hwpx','hwp') {
    try {
        $inputPath = Join-Path $scratch "original.$extension"
        $sourceHash = Digest $inputPath
        $edited = Join-Path $scratch "bold.$extension"
        $undone = Join-Path $scratch "undo.$extension"
        $xmlInput = $inputPath
        if ($extension -eq 'hwp') {
            $xmlInput = Join-Path $scratch 'hwp-original.hwpx'
            Convert-Copy $inputPath $xmlInput
        }
        $before = Read-Body $xmlInput
        if ($before.text -cne $seedText -or $before.lines.Count -lt 2) {
            throw "${extension}: ordinary paragraph wrapping unavailable (text=$($before.text.Length), lines=$($before.lines -join ','))"
        }
        $boundary = $before.lines[1]
        if ($boundary -lt 2 -or $boundary -ge $seedText.Length - 1) { throw 'Invalid interior line break.' }
        $selectedStart = $boundary - 1
        $selectedEnd = $boundary + 1
        if ($Pointer.Count) {
            # At the captured 58% fit view, the first visual line ends at 하 and the next begins at 가.
            $selectedStart = 43
            $selectedEnd = 46
        }
        $editor = Start-TestProcess $install.EditorExecutable @($inputPath) $scratch
        try {
            $window = Wait-EditorWindow $editor "original.$extension — Jueony"
            if ($CapturePointerLayout) {
                Start-Sleep -Milliseconds 250
                Save-ClientImage $window "$extension-before.png"
                Close-Editor $editor
                continue
            }
            if ($Pointer.Count) {
                if ($Pointer.Count -ne 4) { throw 'Provide four client coordinates.' }
                [OwnedEditorKeys]::Move($window,0,0,$false)
                Start-Sleep -Milliseconds 250
                Save-ClientImage $window "$extension-before.png"
                [G110Pointer]::Drag($window,$Pointer[0],$Pointer[1],$Pointer[2],$Pointer[3])
                Start-Sleep -Milliseconds 250
                Save-ClientImage $window "$extension-selected.png"
                Write-Host ("{0} HWND 0x{1:X}; pointer {2}; original SHA-256 {3}" -f $extension,$window.ToInt64(),($Pointer -join ','),$sourceHash)
                [JueonyPortableQa.Menu]::Invoke($window,'굵게')
            } else {
                [OwnedEditorKeys]::Right($window,$boundary - 1)
                [OwnedEditorKeys]::Move($window,0x27,2,$true)
                Write-Host ("{0} HWND 0x{1:X}; line start {2}; Shift+Right x2; Ctrl+B menu fallback={3}; original SHA-256 {4}" -f $extension,$window.ToInt64(),$boundary,$MenuBold.IsPresent,$sourceHash)
                if ($MenuBold) { [JueonyPortableQa.Menu]::Invoke($window,'굵게') }
                else { [OwnedEditorKeys]::Bold($window) }
            }
            Start-Sleep -Milliseconds 150
            Save-TestDocument $window $editor $edited
            [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
            Save-TestDocument $window $editor $undone
            Close-Editor $editor
        } finally { Stop-TestProcess $editor; $editor.Dispose() }

        $editor = Start-TestProcess $install.EditorExecutable @($edited) $scratch
        try { $null = Wait-EditorWindow $editor "bold.$extension — Jueony"; Close-Editor $editor }
        finally { Stop-TestProcess $editor; $editor.Dispose() }
        $xmlEdited = $edited
        $xmlUndone = $undone
        if ($extension -eq 'hwp') {
            $xmlEdited = Join-Path $scratch 'hwp-bold.hwpx'
            $xmlUndone = Join-Path $scratch 'hwp-undo.hwpx'
            Convert-Copy $edited $xmlEdited
            Convert-Copy $undone $xmlUndone
        }
        $after = Read-Body $xmlEdited
        $undo = Read-Body $xmlUndone
        if ((Digest $inputPath) -ne $sourceHash) { throw 'Original changed.' }
        if ($before.text -cne $after.text -or $before.text -cne $undo.text) { throw 'Formatting changed the body text.' }
        for ($index = 0; $index -lt $seedText.Length; $index++) {
            $selected = $index -ge $selectedStart -and $index -lt $selectedEnd
            if ($after.shapes[$index].bold -ne ($selected -or $before.shapes[$index].bold) -or
                $after.shapes[$index].others -cne $before.shapes[$index].others -or
                $undo.shapes[$index].bold -ne $before.shapes[$index].bold -or
                $undo.shapes[$index].others -cne $before.shapes[$index].others) {
                throw "${extension}: character shape mismatch at $index, expected selection [$selectedStart,$selectedEnd)"
            }
        }
        [ordered]@{ format = $extension; hwnd = ('0x{0:X}' -f $window.ToInt64()); lineStart = $boundary;
            selectedStart = $selectedStart; selectedEnd = $selectedEnd; selectedText = $seedText.Substring($selectedStart, $selectedEnd - $selectedStart);
            sourceSha256 = $sourceHash; savedSha256 = Digest $edited; undoSha256 = Digest $undone; normalExit = 0 }
    } catch {
        $failure = "${extension}: $($_.Exception.Message)"
        $failures.Add($failure)
        Write-Warning $failure
    }
}
[ordered]@{ basis = $revision; manifest = $trusted; results = @($results); failures = @($failures.ToArray()) } | ConvertTo-Json -Depth 5 |
    Tee-Object (Join-Path $scratch 'result.json')
if ($failures.Count) { throw 'Installed cross-line formatting did not meet the expected character shapes.' }
