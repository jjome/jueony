#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory,[Parameter(Mandatory)][ValidateSet('Style','Notes','Forms')][string]$Mode,[ValidateSet('hwp','hwpx')][string[]]$Formats = @('hwp','hwpx'),[ValidateSet('footnote','endnote')][string[]]$Notes = @('footnote','endnote'))
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$receipt = Get-Content "$run/kit-result.json" -Raw | ConvertFrom-Json
foreach ($item in @(
    @{ Path="$root/scripts/test-native-editor-portable-install.ps1"; Names=@('Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument') },
    @{ Path="$PSScriptRoot/Test-InstalledStoriesAndPicture.ps1"; Names=@('Use-Editor','End-Dialog','Set-DialogValue','Save-TestCopy') }
)) {
    $ast = [scriptblock]::Create((Get-Content $item.Path -Raw)).Ast
    foreach ($name in $item.Names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        . ([scriptblock]::Create($node.Extent.Text))
    }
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
using System.Threading;
public static class OwnedEditorKeys {
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32",EntryPoint="SendMessageTimeoutW")]
    static extern IntPtr Send(IntPtr window,uint message,UIntPtr key,IntPtr state,uint flags,uint timeout,out UIntPtr result);
    public static void Right(IntPtr window,int count) {
        for(int i=0;i<count;i++)
            if(Send(window,0x100,(UIntPtr)0x27,(IntPtr)1,2,1500,out _)==IntPtr.Zero)
                throw new InvalidOperationException("Editor did not process Right.");
    }
    static void Key(byte key,bool up) {
        uint flags = key==0x25 || key==0x27 ? 1u : 0u;
        keybd_event(key,0,flags | (up?2u:0u),UIntPtr.Zero);
    }
    static void Verify(IntPtr window) {
        if(GetForegroundWindow()!=window) throw new InvalidOperationException("The test-owned editor is not foreground.");
    }
    public static void Move(IntPtr window,byte key,int count,bool shift) {
        SetForegroundWindow(window);
        Thread.Sleep(150);
        Verify(window);
        if(shift) Key(0x10,false);
        try {
            for(int i=0;i<count;i++) {
                Verify(window);
                if(Send(window,0x100,(UIntPtr)key,(IntPtr)1,2,1500,out _)==IntPtr.Zero)
                    throw new InvalidOperationException("Editor did not process the shifted arrow.");
                Thread.Sleep(80);
            }
        } finally { if(shift) Key(0x10,true); }
    }
}
'@
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$install = & "$run/kit/Install-NativeEditorPortable.ps1" -PackageDirectory "$run/kit/package" -ExpectedManifestSha256 $receipt.ManifestSha256 -InstallRoot $scratch
$fixtures = "$root/apps/editor-native/tests/fixtures"
$originals = @()
function Copy-TestFixture([string]$Source,[string]$Leaf) {
    $target = Join-Path $scratch $Leaf
    [IO.File]::Copy($Source,$target)
    return $target
}
if ($Mode -eq 'Style') {
    $source = (Resolve-Path "$root/build/nr25/main-837175fd/import-retry/docx.hwpx").Path
    $originals = @(Get-FileHash -LiteralPath $source)
    $path = Copy-TestFixture $source 'style.hwpx'
    Use-Editor $path {
        param($editor,$window)
        [OwnedEditorKeys]::Right($window,3)
        [OwnedEditorKeys]::Move($window,0x25,2,$true)
        if ([JueonyPortableQa.Menu]::CommandId($window,'새 문단 스타일') -ne 1515) { throw 'Unexpected style command ID.' }
        [JueonyPortableQa.Menu]::Invoke($window,'새 문단 스타일')
        $dialog = Wait-EditorWindow $editor '새 문단 스타일'
        Set-DialogValue $dialog '설치 키보드 검수'
        Save-TestCopy $window $path
    }
    $zip = [IO.Compression.ZipFile]::OpenRead($path)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/header.xml').Open())
        try { $saved = $reader.ReadToEnd() } finally { $reader.Dispose() }
        if (!$saved.Contains('설치 키보드 검수')) { throw 'Saved style declaration missing.' }
    } finally { $zip.Dispose() }
    'PASS keyboard selection opened style 1515 and saved a new style declaration.'
} elseif ($Mode -eq 'Notes') {
    foreach ($format in $Formats) {
        foreach ($note in @(
            @{ Fixture='footnote'; Name='각주'; Steps=2 },
            @{ Fixture='endnote'; Name='미주'; Steps=3 }
        )) {
            if ($note.Fixture -notin $Notes) { continue }
            $source = "$fixtures/win32-body-$($note.Fixture).$format"
            $originals += Get-FileHash -LiteralPath $source
            $path = Copy-TestFixture $source "$($note.Fixture).$format"
            $menu = "캐럿 위치의 $($note.Name) 편집"
            $title = "$($note.Name) 첫 문단 편집"
            $replacement = $null
            Use-Editor $path {
                param($editor,$window)
                [OwnedEditorKeys]::Right($window,$note.Steps)
                [JueonyPortableQa.Menu]::Invoke($window,$menu)
                $dialog = Wait-EditorWindow $editor $title
                $original = [JueonyPortableQa.Menu]::DialogText($dialog,610)
                if (!$original.Contains('😀')) { throw 'Expected synthetic note marker missing.' }
                $script:replacement = $original.Replace('😀','한🙂')
                Write-Host "$format $($note.Name) edit dialog opened at the keyboard-selected marker."
                Set-DialogValue $dialog $replacement
                Save-TestCopy $window $path
            }
            Use-Editor $path {
                param($editor,$window)
                [OwnedEditorKeys]::Right($window,$note.Steps)
                [JueonyPortableQa.Menu]::Invoke($window,$menu)
                $dialog = Wait-EditorWindow $editor $title
                $value = [JueonyPortableQa.Menu]::DialogText($dialog,610)
                End-Dialog $dialog 2
                if ($value -cne $replacement) { throw 'Note did not reopen with the saved value.' }
            }
            "PASS $format $($note.Name) edited, saved and reopened."
        }
    }
} else {
    $workspaces = (New-Item (Join-Path $profile 'Jueony/Workspaces') -ItemType Directory -Force).FullName
    $macros = (New-Item (Join-Path $profile 'Jueony/MacroDefinitions') -ItemType Directory -Force).FullName
    '{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 업무","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[]}]}]}}' |
        Set-Content "$workspaces/workspaces.json" -Encoding utf8NoBOM
    '{"schema":1,"workspace":1,"definitions":[{"name":"합성 양식","needle_template":"CITE-48000","replacement_template":"합성 승인"}]}' |
        Set-Content "$macros/macro-definitions-1.json" -Encoding utf8NoBOM
    $source = (Resolve-Path "$root/build/nr25/main-837175fd/import-retry/docx.hwpx").Path
    $originals += Get-FileHash -LiteralPath $source
    $hwpx = Copy-TestFixture $source 'form.hwpx'
    $hwp = "$scratch/form.hwp"
    $null = & $install.CommandLineExecutable convert $hwpx $hwp
    if ($LASTEXITCODE) { throw 'Could not prepare synthetic HWP form.' }
    foreach ($format in $Formats) {
        $path = "$scratch/form.$format"
        $before = (Get-FileHash -LiteralPath $path).Hash
        $output = "$scratch/form-copy.$format"
        try { Use-Editor $path {
            param($editor,$window)
            [JueonyPortableQa.Menu]::Invoke($window,'업무 반복 치환 정의')
            $library = Wait-EditorWindow $editor '저장된 반복 치환'
            [PdfReferenceList]::Select($library,611,$false)
            [PdfReferenceList]::Click($library,622)
            $variables = Wait-EditorWindow $editor '본문 반복 치환'
            Write-Host "$format form variable dialog opened."
            End-Dialog $variables 1
            $review = Wait-EditorWindow $editor '업무 양식 사본 확인'
            Write-Host "$format form approval dialog opened."
            End-Dialog $review 1
            $save = Wait-EditorWindow $editor '새 파일로 저장'
            Write-Host "$format form Shell save dialog opened."
            $deadline = [DateTime]::UtcNow.AddSeconds(8)
            while (![JueonyPortableQa.Menu]::SetFilename($save,$output)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Shell filename control unavailable.' }
                Start-Sleep -Milliseconds 100
            }
            End-Dialog $save 1
            if (!(Test-Path -LiteralPath $output)) { throw 'Form copy not published.' }
        } } finally {
            if ((Get-FileHash -LiteralPath $path).Hash -ne $before) { throw 'Form original changed.' }
            Write-Host "$format form original hash preserved."
        }
        $inspect = & $install.CommandLineExecutable inspect $output
        if ($LASTEXITCODE -or ($inspect|ConvertFrom-Json).format -cne $format -or
            (Get-FileHash -LiteralPath $path).Hash -ne $before) { throw 'Form output or original failed verification.' }
        "PASS $format approved copy reopened and original preserved."
    }
}
if (Compare-Object $originals (Get-FileHash -LiteralPath $originals.Path) -Property Path,Hash) { throw 'Fixture source changed.' }
$null = & "$run/kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
'PASS source and installed package hashes preserved.'
