#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$receipt = Get-Content "$run/kit-result.json" -Raw | ConvertFrom-Json
$ast = [scriptblock]::Create((Get-Content "$root/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow') {
    $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
    . ([scriptblock]::Create($node.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
$helper = Get-Content "$PSScriptRoot/Test-InstalledPdfReference.ps1" -Raw
Add-Type -TypeDefinition ([regex]::Match($helper,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PictureHit {
    [StructLayout(LayoutKind.Sequential)] struct Rect {public int l,t,r,b;}
    [DllImport("user32")] static extern bool GetClientRect(IntPtr w,out Rect rect);
    [DllImport("user32")] static extern uint GetDpiForWindow(IntPtr w);
    [DllImport("user32",EntryPoint="SendMessageTimeoutW")]
    static extern IntPtr Send(IntPtr w,uint m,UIntPtr p,IntPtr l,uint flags,uint ms,out UIntPtr result);
    public static void Select(IntPtr w,double x,double y) {
        GetClientRect(w,out Rect rect);
        double scale=GetDpiForWindow(w)/96.0, tab=28*scale, height=rect.b-tab-30*scale;
        double zoom=Math.Min(1,Math.Min((rect.r/scale-48)/793.7,(height/scale-48)/1122.5));
        int px=(int)Math.Round((rect.r-793.7*zoom*scale)/2+x*zoom*scale);
        int py=(int)Math.Round(tab+(height-1122.5*zoom*scale)/2+y*zoom*scale);
        IntPtr point=(IntPtr)((py<<16)|(px&0xffff));
        if(Send(w,0x201,(UIntPtr)1,point,2,1500,out _)==IntPtr.Zero ||
           Send(w,0x202,UIntPtr.Zero,point,2,1500,out _)==IntPtr.Zero)
            throw new InvalidOperationException("Editor did not process picture hit test.");
    }
}
'@
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$install = & "$run/kit/Install-NativeEditorPortable.ps1" -PackageDirectory "$run/kit/package" -ExpectedManifestSha256 $receipt.ManifestSha256 -InstallRoot $scratch
$sources = @('story.hwpx','picture-caption.hwpx','floating-behind-text-png.hwpx') | ForEach-Object {
    $path = "$root/apps/editor-native/tests/fixtures/$_"
    [IO.File]::Copy($path,"$scratch/$_")
    Get-FileHash -LiteralPath $path
}
$copies = Get-FileHash -LiteralPath "$scratch/story.hwpx","$scratch/picture-caption.hwpx","$scratch/floating-behind-text-png.hwpx"
function Use-Editor([string]$Document,[scriptblock]$Action) {
    $editor = Start-TestProcess $install.EditorExecutable @($Document) $scratch
    try {
        $window = Wait-EditorWindow $editor "$([IO.Path]::GetFileName($Document)) — Jueony"
        & $Action $editor $window
        if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
            throw 'Installed editor did not close normally.'
        }
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
}
function Open-EditDialog($Editor,$Window,[string]$Title,[switch]$Picture,[string]$DialogTitle = $Title) {
    if (!$Picture) {
        [JueonyPortableQa.Menu]::Invoke($Window,$Title)
        return (Wait-EditorWindow $Editor $DialogTitle)
    }
    $rows = if ($DialogTitle -ne $Title) { @(172,165,178,155,185) } else { @(105,90,120,135,150,165,180,195,75,210) }
    $columns = if ($DialogTitle -ne $Title) { @(214,200,224,232) } else { @(150,165,180,195,210,225,240,270,120,300) }
    foreach ($y in $rows) {
        foreach ($x in $columns) {
            [PictureHit]::Select($Window,$x,$y)
            [JueonyPortableQa.Menu]::Invoke($Window,$Title)
            Start-Sleep -Milliseconds 160
            $dialog = [JueonyPortableQa.Menu]::FindWindow($Editor.Id,$DialogTitle)
            if ($dialog -ne [IntPtr]::Zero) { return $dialog }
        }
    }
    throw "Could not open the selected picture dialog '$Title'."
}
function End-Dialog([IntPtr]$Dialog,[int]$Button) {
    [PdfReferenceList]::Click($Dialog,$Button)
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while ([PdfReferenceList]::IsWindow($Dialog)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "Dialog did not close after button $Button." }
        Start-Sleep -Milliseconds 100
    }
}
function Set-DialogValue([IntPtr]$Dialog,[string]$Text) {
    if (![JueonyPortableQa.Menu]::SetDialogText($Dialog,610,$Text)) { throw 'Edit field unavailable.' }
    End-Dialog $Dialog 1
}
function Save-TestCopy([IntPtr]$Window,[string]$Output) {
    $before = (Get-FileHash -LiteralPath $Output).Hash
    [JueonyPortableQa.Menu]::Invoke($Window,'저장')
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    while ((Get-FileHash -LiteralPath $Output).Hash -ceq $before) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The test copy was not saved.' }
        Start-Sleep -Milliseconds 100
    }
}
function Get-PngPayloadHashes([string]$Document) {
    $archive = [IO.Compression.ZipFile]::OpenRead($Document)
    try {
        foreach ($entry in $archive.Entries | Where-Object FullName -match '^BinData/.+\.png$') {
            $stream = $entry.Open()
            try { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) }
            finally { $stream.Dispose() }
        }
    } finally { $archive.Dispose() }
}
$header = '합성 머리말 검수'
$caption = '합성 그림 캡션 검수'
$size = '3750, 2100'
$headerOut = "$scratch/header-saved.hwpx"
$pictureOut = "$scratch/picture-saved.hwpx"
$pngOut = "$scratch/png-saved.hwpx"
[IO.File]::Copy("$scratch/story.hwpx",$headerOut)
[IO.File]::Copy("$scratch/picture-caption.hwpx",$pictureOut)
[IO.File]::Copy("$scratch/floating-behind-text-png.hwpx",$pngOut)
Use-Editor $headerOut {
    param($editor,$window)
    Set-DialogValue (Open-EditDialog $editor $window '머리말 편집') $header
    Save-TestCopy $window $headerOut
}
Use-Editor $headerOut {
    param($editor,$window)
    $dialog = Open-EditDialog $editor $window '머리말 편집'
    $value = [JueonyPortableQa.Menu]::DialogText($dialog,610)
    End-Dialog $dialog 2
    if ($value -cne $header) { throw 'Saved header did not reopen.' }
}
'PASS installed header edited, saved, and reopened.'
Use-Editor $pictureOut {
    param($editor,$window)
    Set-DialogValue (Open-EditDialog $editor $window '개체 캡션 마지막 문단 편집' -Picture) $caption
    Save-TestCopy $window $pictureOut
}
Use-Editor $pictureOut {
    param($editor,$window)
    $dialog = Open-EditDialog $editor $window '개체 캡션 마지막 문단 편집' -Picture
    $value = [JueonyPortableQa.Menu]::DialogText($dialog,610)
    End-Dialog $dialog 2
    if ($value -cne $caption) { throw "Unexpected saved caption: $value" }
}
'PASS installed picture caption edited, saved, and reopened.'
Use-Editor $pngOut {
    param($editor,$window)
    End-Dialog (Open-EditDialog $editor $window '그림 크기 속성' -Picture -DialogTitle '그림 크기 속성 · 배치') 1
    Save-TestCopy $window $pngOut
}
Use-Editor $pngOut {
    param($editor,$window)
    Set-DialogValue (Open-EditDialog $editor $window '그림 크기 속성' -Picture) $size
    Save-TestCopy $window $pngOut
}
Use-Editor $pngOut {
    param($editor,$window)
    $dialog = Open-EditDialog $editor $window '그림 크기 속성' -Picture
    $value = [JueonyPortableQa.Menu]::DialogText($dialog,610)
    End-Dialog $dialog 2
    if ($value -cne $size) { throw "Unexpected saved PNG size: $value" }
}
'PASS installed PNG inline placement and resize saved and reopened.'
$originalPng = @(Get-PngPayloadHashes "$scratch/floating-behind-text-png.hwpx" | Sort-Object)
$savedPng = @(Get-PngPayloadHashes $pngOut | Sort-Object)
if (!$originalPng.Count -or (Compare-Object $originalPng $savedPng)) { throw 'Embedded PNG bytes changed.' }
if ((Compare-Object $copies (Get-FileHash -LiteralPath $copies.Path) -Property Path,Hash) -or
    (Compare-Object $sources (Get-FileHash -LiteralPath $sources.Path) -Property Path,Hash)) { throw 'An input changed.' }
$null = & "$run/kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
'PASS embedded PNG, original fixtures, and installed package hashes preserved.'
