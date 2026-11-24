#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$BuildRun,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [Parameter(Mandatory)][string]$PdfFixture,
    [Parameter(Mandatory)][string]$PdfTextTool,
    [Parameter(Mandatory)][string]$PopplerDllDirectory
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$digest = (Get-Content "$run/package-result.json" -Raw | ConvertFrom-Json).ManifestSha256
$ast = [scriptblock]::Create((Get-Content "$root/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Stop-TestProcess','Wait-EditorWindow') {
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
using System.Text;
public static class PdfReferenceList {
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr dialog,int id);
    [DllImport("user32")] public static extern bool IsWindow(IntPtr window);
    [DllImport("user32",EntryPoint="PostMessageW")]
    static extern bool Post(IntPtr h,uint m,UIntPtr w,IntPtr l);
    [DllImport("user32",EntryPoint="SendMessageTimeoutW")]
    static extern IntPtr Send(IntPtr h,uint m,UIntPtr w,IntPtr l,uint f,uint t,out IntPtr result);
    [DllImport("user32",EntryPoint="SendMessageTimeoutW",CharSet=CharSet.Unicode)]
    static extern IntPtr Read(IntPtr h,uint m,UIntPtr w,StringBuilder l,uint f,uint t,out IntPtr result);
    static IntPtr Invoke(IntPtr h,uint m,uint w,IntPtr l) {
        if(h==IntPtr.Zero || Send(h,m,(UIntPtr)w,l,2,2000,out IntPtr result)==IntPtr.Zero)
            throw new InvalidOperationException("PDF reference dialog message failed.");
        return result;
    }
    public static int Count(IntPtr dialog,int id) { return Invoke(GetDlgItem(dialog,id),0x18b,0,IntPtr.Zero).ToInt32(); }
    public static string Entry(IntPtr dialog,int id,uint index) {
        IntPtr list=GetDlgItem(dialog,id);
        int length=Invoke(list,0x18a,index,IntPtr.Zero).ToInt32();
        if(length<0 || length>4096) throw new InvalidOperationException("Invalid reference label length.");
        var label=new StringBuilder(length+1);
        if(Read(list,0x189,(UIntPtr)index,label,2,2000,out IntPtr result)==IntPtr.Zero || result.ToInt32()!=length)
            throw new InvalidOperationException("Could not read reference label.");
        return label.ToString();
    }
    public static void Click(IntPtr dialog,int id) {
        IntPtr button=GetDlgItem(dialog,id);
        if(button==IntPtr.Zero || !Post(button,0x00f5,UIntPtr.Zero,IntPtr.Zero))
            throw new InvalidOperationException("PDF reference button click failed.");
    }
    public static void Select(IntPtr dialog,int id,bool multi) { Select(dialog,id,multi,0); }
    public static void Select(IntPtr dialog,int id,bool multi,int row) {
        IntPtr list=GetDlgItem(dialog,id);
        Invoke(list,multi ? 0x185u : 0x186u,multi ? 1u : (uint)row,multi ? (IntPtr)row : IntPtr.Zero);
        Invoke(dialog,0x111,(uint)id|0x10000u,list);
    }
}
'@
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$references = (New-Item "$scratch/references" -ItemType Directory).FullName
$install = & "$run/kit/Install-NativeEditorPortable.ps1" -PackageDirectory "$run/kit/package" -ExpectedManifestSha256 $digest -InstallRoot $scratch
$source = (Resolve-Path -LiteralPath $PdfFixture).Path
$before = (Get-FileHash -LiteralPath $source).Hash
$copy = Join-Path $references 'synthetic.pdf'
[IO.File]::Copy($source,$copy)
$tool = (Resolve-Path -LiteralPath $PdfTextTool).Path
$dll = (Resolve-Path -LiteralPath $PopplerDllDirectory).Path
$toolHash = (Get-FileHash -LiteralPath $tool).Hash
if ($toolHash -ne '1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f') { throw 'Unexpected Poppler executable digest.' }
$toolPath = "$dll;$(Split-Path -Parent $tool);$env:SystemRoot/System32;$env:SystemRoot"
$toolStart = [Diagnostics.ProcessStartInfo]::new($tool)
$toolStart.UseShellExecute = $false
$toolStart.RedirectStandardOutput = $true
$toolStart.Environment['PATH'] = $toolPath
foreach ($arg in '-enc','UTF-8',$copy,'-') { $toolStart.ArgumentList.Add($arg) }
$toolChild = [Diagnostics.Process]::Start($toolStart)
try {
    $output = $toolChild.StandardOutput.ReadToEndAsync()
    if (!$toolChild.WaitForExit(10000) -or $toolChild.ExitCode -ne 0) { throw 'Standalone pdftotext failed.' }
    $query = [regex]::Match($output.GetAwaiter().GetResult(),'[A-Za-z]{4,}').Value
    if (!$query) { throw 'The synthetic PDF fixture needs an ASCII search term.' }
} finally { Stop-TestProcess $toolChild; $toolChild.Dispose() }
$workspaceFolder = (New-Item (Join-Path $profile 'Jueony/Workspaces') -ItemType Directory -Force).FullName
$snapshot = Join-Path $workspaceFolder 'workspaces.json'
@{schema=1;state=@{revision=1;next_id=4;active_workspace=1;workspaces=@(
    @{id=1;name='합성 PDF 검수';active_thread=2;threads=@(@{id=2;title='합성';messages=@()});
      linked_folders=@(@{id=3;directory=('\\?\'+$references)})}
)}} | ConvertTo-Json -Depth 12 | Set-Content $snapshot -Encoding utf8NoBOM
$workspaceHash = (Get-FileHash -LiteralPath $snapshot).Hash
foreach ($configured in $false,$true) {
    $launch = [Diagnostics.ProcessStartInfo]::new($install.EditorExecutable)
    $launch.UseShellExecute = $false
    $launch.WorkingDirectory = $scratch
    $launch.Environment['PATH'] = $toolPath
    $launch.Environment['TEMP'] = $scratch
    $launch.Environment['TMP'] = $scratch
    $null = $launch.Environment.Remove('JUEONY_PDFTOTEXT')
    if ($configured) { $launch.Environment['JUEONY_PDFTOTEXT'] = $tool }
    $editor = [Diagnostics.Process]::Start($launch)
    try {
        $window = Wait-EditorWindow $editor 'Jueony'
        $deadline = [DateTime]::UtcNow.AddSeconds(6)
        while ($true) {
            try { [JueonyPortableQa.Menu]::Invoke($window,'참고 자료와 AI 요청'); break }
            catch {
                if ([DateTime]::UtcNow -ge $deadline) { throw }
                Start-Sleep -Milliseconds 100
            }
        }
        $browser = Wait-EditorWindow $editor '연결된 참고 문서 선택'
        $count = [PdfReferenceList]::Count($browser,103)
        if (!$configured) {
            if ($count -ne 0) { throw 'PATH alone made PDF references available.' }
            [JueonyPortableQa.Menu]::Command($browser,2)
            'PASS PDF hidden with pdftotext on PATH but no explicit configuration.'
        } else {
            if ($count -ne 1) { throw "Expected one PDF with explicit configuration, found $count." }
            [PdfReferenceList]::Select($browser,103,$true)
            [PdfReferenceList]::Click($browser,1)
            try { $search = Wait-EditorWindow $editor '참고 자료 인용문 선택' }
            catch {
                if ([PdfReferenceList]::IsWindow($browser)) {
                    throw "PDF browser remained open: $([JueonyPortableQa.Menu]::DialogText($browser,100))"
                }
                throw 'PDF browser closed without opening the citation selector.'
            }
            if (![JueonyPortableQa.Menu]::SetDialogText($search,107,$query)) { throw 'Could not set PDF query.' }
            [PdfReferenceList]::Click($search,108)
            $deadline = [DateTime]::UtcNow.AddSeconds(10)
            while ([PdfReferenceList]::Count($search,109) -lt 1) {
                if ([DateTime]::UtcNow -ge $deadline) {
                    throw "No PDF citation match for '$query'. $([JueonyPortableQa.Menu]::DialogText($search,100))"
                }
                Start-Sleep -Milliseconds 100
            }
            [PdfReferenceList]::Select($search,109,$false)
            $excerpt = [JueonyPortableQa.Menu]::DialogText($search,110)
            if (!$excerpt.Contains($query)) { throw 'PDF citation did not contain the synthetic query.' }
            [JueonyPortableQa.Menu]::Command($search,2)
            'PASS configured pdftotext returned a PDF citation; canceled before provider input.'
        }
        $deadline = [DateTime]::UtcNow.AddSeconds(5)
        while (!$editor.CloseMainWindow()) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'Editor window did not close.' }
            $editor.Refresh()
            Start-Sleep -Milliseconds 100
        }
        if (!$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) { throw 'Editor did not exit normally.' }
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
}
if ((Get-FileHash $source).Hash -ne $before -or (Get-FileHash $copy).Hash -ne $before -or
    (Get-FileHash $snapshot).Hash -ne $workspaceHash -or (Test-Path (Join-Path $profile 'Jueony/ModelCredentials'))) {
    throw 'An input or isolated profile fixture changed.'
}
'PASS source, copied PDF, and synthetic workspace preserved; no credential directory.'
