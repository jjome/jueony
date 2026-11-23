#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$kit = Join-Path $run 'kit'
$digest = (Get-Content "$run/package-result.json" -Raw | ConvertFrom-Json).ManifestSha256
$ast = [scriptblock]::Create((Get-Content "$root/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument') {
    $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
    . ([scriptblock]::Create($node.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class TableFillProbe {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int l,t,r,b; }
    [DllImport("user32")] static extern bool GetClientRect(IntPtr w,out Rect rect);
    [DllImport("user32")] static extern uint GetDpiForWindow(IntPtr w);
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr w,int id);
    [DllImport("user32")] public static extern bool IsWindow(IntPtr w);
    [DllImport("user32", EntryPoint="PostMessageW")]
    static extern bool Post(IntPtr w,uint m,UIntPtr p,IntPtr data);
    [DllImport("user32", EntryPoint="SendMessageTimeoutW")]
    static extern IntPtr Send(IntPtr w,uint m,UIntPtr p,IntPtr data,uint flags,uint ms,out UIntPtr result);
    static void Invoke(IntPtr w,uint m,uint p,int data) {
        if(Send(w,m,(UIntPtr)p,(IntPtr)data,2,1500,out _)==IntPtr.Zero)
            throw new InvalidOperationException("Editor did not process window input.");
    }
    public static void Select(IntPtr w,double x,double y) {
        GetClientRect(w,out Rect rect);
        double scale=GetDpiForWindow(w)/96.0;
        double tab=28*scale, height=rect.b-tab-30*scale;
        double zoom=Math.Min(1,Math.Min((rect.r/scale-48)/793.7,(height/scale-48)/1122.5));
        int px=(int)Math.Round((rect.r-793.7*zoom*scale)/2+x*zoom*scale);
        int py=(int)Math.Round(tab+(height-1122.5*zoom*scale)/2+y*zoom*scale);
        int point=(py<<16)|(px&0xffff);
        Invoke(w,0x0100,27,1);
        Invoke(w,0x0201,1,point);
        Invoke(w,0x0202,0,point);
        Invoke(w,0x0100,116,1);
        Invoke(w,0x0100,40,1);
        Invoke(w,0x0100,40,1);
    }
    public static void Confirm(IntPtr dialog) {
        IntPtr yes=GetDlgItem(dialog,6);
        if(yes==IntPtr.Zero || !Post(yes,0x00f5,UIntPtr.Zero,IntPtr.Zero))
            throw new InvalidOperationException("Could not click the confirmation button.");
    }
}
'@
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$install = & "$kit/Install-NativeEditorPortable.ps1" -PackageDirectory "$kit/package" -ExpectedManifestSha256 $digest -InstallRoot $scratch
$source = "$root/apps/editor-native/tests/fixtures/narrow-table.hwpx"
$sourceHash = (Get-FileHash -LiteralPath $source).Hash
function New-Fixture([string]$Path,[string]$First,[string]$Second) {
    [IO.File]::Copy($source,$Path)
    $zip = [IO.Compression.ZipFile]::Open($Path,[IO.Compression.ZipArchiveMode]::Update)
    try {
        $entry = $zip.GetEntry('Contents/section0.xml')
        $reader = [IO.StreamReader]::new($entry.Open())
        try { $doc = [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
        $table = $doc.SelectSingleNode("//*[local-name()='tbl']")
        $rows = $table.SelectNodes("./*[local-name()='tr']")
        $third = $rows[1].CloneNode($true)
        foreach ($cell in $third.SelectNodes(".//*[local-name()='cellAddr']")) { $cell.SetAttribute('rowAddr','2') }
        $null = $table.AppendChild($third)
        $table.SetAttribute('rowCnt','3')
        $rows = $table.SelectNodes("./*[local-name()='tr']")
        $rows[0].SelectSingleNode(".//*[local-name()='t']").InnerText = $First
        $rows[1].SelectSingleNode(".//*[local-name()='t']").InnerText = $Second
        $rows[2].SelectSingleNode(".//*[local-name()='t']").InnerText = '기존값'
        $positions = $third.SelectNodes(".//*[local-name()='p']")
        for($i=0;$i -lt $positions.Count;$i++) { $positions[$i].SetAttribute('id',[string](100+$i)) }
        $entry.Delete()
        $writer = [IO.StreamWriter]::new($zip.CreateEntry('Contents/section0.xml').Open(),[Text.UTF8Encoding]::new($false))
        try { $writer.Write($doc.OuterXml) } finally { $writer.Dispose() }
    } finally { $zip.Dispose() }
}
function Invoke-Fill([string]$Name,[string]$Menu,[string]$Title,[string]$First,[string]$Second,[string]$Middle,[string]$Last) {
    $inputFile = Join-Path $scratch "$Name.hwpx"
    $output = Join-Path $scratch "$Name-filled.hwpx"
    New-Fixture $inputFile $First $Second
    $before = (Get-FileHash -LiteralPath $inputFile).Hash
    $editor = Start-TestProcess $install.EditorExecutable @($inputFile) $scratch
    try {
        $window = Wait-EditorWindow $editor "$Name.hwpx — Jueony"
        $dialog = [IntPtr]::Zero
        foreach($y in 105,115,125,135,145,155,90,80,165,175,190,210,230) {
            foreach($x in 125,150,100,175) {
                [TableFillProbe]::Select($window,$x,$y)
                [JueonyPortableQa.Menu]::Invoke($window,$Menu)
                Start-Sleep -Milliseconds 170
                $dialog = [JueonyPortableQa.Menu]::FindWindow($editor.Id,$Title)
                if($dialog -ne [IntPtr]::Zero){break}
            }
            if($dialog -ne [IntPtr]::Zero){break}
        }
        if($dialog -eq [IntPtr]::Zero){throw "No confirmation for $Name."}
        [TableFillProbe]::Confirm($dialog)
        $deadline=[DateTime]::UtcNow.AddSeconds(10)
        while([TableFillProbe]::IsWindow($dialog)){
            if([DateTime]::UtcNow -ge $deadline){throw 'Confirmation did not close.'}
            Start-Sleep -Milliseconds 100
        }
        Save-TestDocument $window $editor $output
        $zip=[IO.Compression.ZipFile]::OpenRead($output)
        try {
            $reader=[IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
            try {$doc=[xml]$reader.ReadToEnd()} finally {$reader.Dispose()}
            $rows=$doc.SelectNodes("//*[local-name()='tbl']/*[local-name()='tr']")
            $values=@(foreach($row in $rows){$row.SelectSingleNode("./*[local-name()='tc'][1]//*[local-name()='t']").InnerText})
            if(($values -join '|') -cne "$First|$Middle|$Last"){throw "Unexpected saved sequence: $($values -join ' | ')"}
        } finally {$zip.Dispose()}
        if((Get-FileHash -LiteralPath $inputFile).Hash -cne $before){throw 'Input changed.'}
        if(!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0){throw 'Editor did not close normally.'}
        "PASS $Name $($values -join ' | ')"
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
}
Invoke-Fill 'integer' '정수 채우기...' '정수 채우기' '007' '010' '010' '013'
Invoke-Fill 'monthly' '날짜 채우기 (한 달씩)...' '날짜 채우기' '2024-01-31' '' '2024-02-29' '2024-03-31'
if((Get-FileHash -LiteralPath $source).Hash -cne $sourceHash){throw 'Fixture source changed.'}
