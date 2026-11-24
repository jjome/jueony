#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory,[ValidateSet('Style','NewStyle','Notes','Forms','Recovery','DocumentMenus','FileDialogs')][Parameter(Mandatory)][string]$Mode,[ValidateSet('hwp','hwpx')][string[]]$Formats = @('hwp','hwpx'),[ValidateSet('footnote','endnote')][string[]]$Notes = @('footnote','endnote'),[string]$StyleFixture,[switch]$StyleCommandOnly,[switch]$SaveNewStyle,[ValidateSet('hwp','hwpx')][string]$RecoveryFormat='hwpx',[switch]$FileErrorProbe)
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
    [DllImport("user32")] static extern IntPtr GetMenu(IntPtr window);
    [DllImport("user32")] static extern IntPtr GetSubMenu(IntPtr menu,int index);
    [DllImport("user32")] static extern int GetMenuItemCount(IntPtr menu);
    [DllImport("user32")] static extern uint GetMenuState(IntPtr menu,uint item,uint flags);
    [DllImport("user32")] static extern bool PostMessageW(IntPtr window,uint message,UIntPtr wparam,IntPtr lparam);
    public static void CloseDialog(IntPtr dialog) {
        if(!PostMessageW(dialog,0x10,UIntPtr.Zero,IntPtr.Zero))
            throw new InvalidOperationException("Could not post close to the owned dialog.");
    }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left,top,right,bottom; }
    [StructLayout(LayoutKind.Sequential)] struct GuiThreadInfo {
        public int size;
        public uint flags;
        public IntPtr active,focus,capture,menuOwner,moveSize,caret;
        public Rect caretBounds;
    }
    delegate bool EnumWindow(IntPtr window,IntPtr context);
    [DllImport("user32")] static extern bool EnumWindows(EnumWindow callback,IntPtr context);
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr window,int id);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window,out uint processId);
    [DllImport("user32")] static extern bool GetGUIThreadInfo(uint threadId,ref GuiThreadInfo info);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window,out Rect bounds);
    [DllImport("user32")] public static extern bool PrintWindow(IntPtr window,IntPtr dc,uint flags);
    public static int[] Size(IntPtr window) {
        if(!GetWindowRect(window,out Rect bounds)) throw new InvalidOperationException("Window geometry unavailable.");
        return new[]{bounds.right-bounds.left,bounds.bottom-bounds.top};
    }
    public static bool IsForeground(IntPtr window) { return GetForegroundWindow()==window; }
    [DllImport("user32",EntryPoint="SendMessageTimeoutW")]
    static extern IntPtr Send(IntPtr window,uint message,UIntPtr key,IntPtr state,uint flags,uint timeout,out UIntPtr result);
    public static void Right(IntPtr window,int count) {
        for(int i=0;i<count;i++)
            if(Send(window,0x100,(UIntPtr)0x27,(IntPtr)1,2,1500,out _)==IntPtr.Zero)
                throw new InvalidOperationException("Editor did not process Right.");
    }
    public static void Text(IntPtr window,string text) {
        foreach(char unit in text)
            if(Send(window,0x102,(UIntPtr)unit,(IntPtr)1,2,1500,out _)==IntPtr.Zero)
                throw new InvalidOperationException("Editor did not process test text.");
    }
    public static IntPtr FindTextDialog(uint process) {
        IntPtr found=IntPtr.Zero;
        EnumWindows((window,context) => {
            GetWindowThreadProcessId(window,out uint owner);
            if(owner!=process || GetDlgItem(window,1152)==IntPtr.Zero) return true;
            found=window;
            return false;
        },IntPtr.Zero);
        return found;
    }
    public static void OpenMenu(IntPtr window,char mnemonic) {
        SetForegroundWindow(window);
        Verify(window);
        if(!PostMessageW(window,0x112,(UIntPtr)0xF100,(IntPtr)mnemonic))
            throw new InvalidOperationException("Could not send the menu mnemonic.");
    }
    public static void ChooseMenuItem(IntPtr window,int menuIndex,uint command) {
        Verify(window);
        var gui = new GuiThreadInfo { size=Marshal.SizeOf<GuiThreadInfo>() };
        if(!GetGUIThreadInfo(GetWindowThreadProcessId(window,out _),ref gui) ||
            gui.menuOwner!=window || (gui.flags & 4)==0)
            throw new InvalidOperationException("The editor thread did not enter native menu mode.");
        IntPtr menu=GetSubMenu(GetMenu(window),menuIndex);
        int count=GetMenuItemCount(menu);
        for(int i=0;i<count;i++) {
            uint state=GetMenuState(menu,command,0);
            if(state!=uint.MaxValue && (state & 0x80)!=0) {
                MenuKey(window,0x0D);
                return;
            }
            MenuKey(window,0x28);
        }
        throw new InvalidOperationException("The command did not highlight in the native menu.");
    }
    static void MenuKey(IntPtr window,uint key) {
        if(!PostMessageW(window,0x100,(UIntPtr)key,(IntPtr)1))
            throw new InvalidOperationException("Could not send native menu key.");
        Thread.Sleep(50);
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
                Key(key,false); Key(key,true);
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
function Save-WindowEvidence([IntPtr]$Window,[string]$Name) {
    try {
        Add-Type -AssemblyName System.Drawing.Common
        $size = [OwnedEditorKeys]::Size($Window)
        $bitmap = [Drawing.Bitmap]::new($size[0],$size[1])
        try {
            $graphics = [Drawing.Graphics]::FromImage($bitmap)
            try {
                $dc = $graphics.GetHdc()
                try {
                    if (![OwnedEditorKeys]::PrintWindow($Window,$dc,2)) { throw 'PrintWindow failed.' }
                } finally { $graphics.ReleaseHdc($dc) }
            } finally { $graphics.Dispose() }
            $bitmap.Save((Join-Path $scratch "$Name.png"),[Drawing.Imaging.ImageFormat]::Png)
            Write-Host "Window capture: $Name.png"
        } finally { $bitmap.Dispose() }
    } catch { Write-Host "Window capture unavailable: $($_.Exception.Message)" }
}
function Copy-TestFixture([string]$Source,[string]$Leaf) {
    $target = Join-Path $scratch $Leaf
    [IO.File]::Copy($Source,$target)
    return $target
}
function Invoke-NativeDocumentMenu([IntPtr]$Window,[string]$Menu,[string]$Label,[uint32]$Command) {
    if ([JueonyPortableQa.Menu]::CommandId($Window,$Label) -ne $Command) { throw "Unexpected menu ID for '$Label'." }
    $index = if ($Menu -eq 'File') { 0 } else { 1 }
    $mnemonic = if ($Menu -eq 'File') { 'f' } else { 'e' }
    [OwnedEditorKeys]::OpenMenu($Window,$mnemonic)
    Start-Sleep -Milliseconds 350
    [OwnedEditorKeys]::ChooseMenuItem($Window,$index,$Command)
}
function Read-HwpxEntry([string]$Path,[string]$Entry) {
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry($Entry).Open())
        try { return $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
}
function Write-RecoveryFixture([string]$Folder,[string]$Document,[uint64]$Id) {
    $null = New-Item -Path $Folder -ItemType Directory -Force
    $key = '0123456789ABCDEFGHIJKLMN'
    $path = Join-Path $Folder "draft-$key.snapshot"
    $payload = [IO.File]::ReadAllBytes($Document)
    $header = [byte[]]::new(60)
    [Text.Encoding]::ASCII.GetBytes('JUEONYRC').CopyTo($header,0)
    $header[8] = 1
    $header[10] = if ([IO.Path]::GetExtension($Document) -ieq '.hwp') { 1 } else { 2 }
    [Text.Encoding]::ASCII.GetBytes($key).CopyTo($header,12)
    [BitConverter]::GetBytes($Id).CopyTo($header,36)
    [BitConverter]::GetBytes([uint64]7).CopyTo($header,44)
    [BitConverter]::GetBytes([uint64]$payload.Length).CopyTo($header,52)
    $digest = [Security.Cryptography.SHA256]::HashData([byte[]]($header + $payload))
    [IO.File]::WriteAllBytes($path,[byte[]]($header + $digest + $payload))
    Get-FileHash -LiteralPath $path
}
function Set-FilePickerPath([IntPtr]$Dialog,[string]$Path) {
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while (![JueonyPortableQa.Menu]::SetFilename($Dialog,$Path)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Shell filename field unavailable.' }
        Start-Sleep -Milliseconds 100
    }
}
function Assert-NoSaveAfterCancel($Editor,[IntPtr]$Window,[string]$Path) {
    [JueonyPortableQa.Menu]::Invoke($Window,'새 이름으로 저장')
    $dialog = Wait-EditorWindow $Editor '새 파일로 저장'
    Set-FilePickerPath $dialog $Path
    End-Dialog $dialog 2
    if (Test-Path -LiteralPath $Path) { throw 'Canceled Save As created a file.' }
}
function Assert-FileErrorDismissed($Editor,[IntPtr]$Window,[string]$Format,[string]$Title) {
    $invalid = [IO.Path]::Combine($scratch,"dialog-invalid.$Format")
    'Synthetic invalid document' | Set-Content -LiteralPath $invalid -Encoding utf8NoBOM
    $script:originals += Get-FileHash -LiteralPath $invalid
    [JueonyPortableQa.Menu]::Invoke($Window,'열기')
    $picker = Wait-EditorWindow $Editor '문서 열기'
    Set-FilePickerPath $picker $invalid
    [JueonyPortableQa.Menu]::Command($picker,1)
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while ([PdfReferenceList]::IsWindow($picker)) {
        if ([DateTime]::UtcNow -ge $deadline) {
            Save-WindowEvidence $picker "$Format-invalid-picker"
            throw 'Shell Open did not submit the invalid document path.'
        }
        Start-Sleep -Milliseconds 100
    }
    $errorDialog = Wait-EditorWindow $Editor 'Jueony'
    if ([JueonyPortableQa.Menu]::Owner($errorDialog) -ne $Window) { throw 'The file error did not belong to the document window.' }
    Save-WindowEvidence $errorDialog "$Format-file-error"
    [OwnedEditorKeys]::CloseDialog($errorDialog)
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while ([PdfReferenceList]::IsWindow($errorDialog)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'File error dialog did not close.' }
        Start-Sleep -Milliseconds 100
    }
    $null = Wait-EditorWindow $Editor $Title
    "PASS $Format invalid input raised an owned dismissible dialog and retained the original binding."
}
if ($Mode -eq 'FileDialogs') {
    $fixture = (Resolve-Path "$PSScriptRoot/fixtures/business-form.docx").Path
    $fixtureDigest = Get-FileHash -LiteralPath $fixture
    $originals += $fixtureDigest
    $hwpxSource = [IO.Path]::Combine($scratch,'dialog-original.hwpx')
    $null = & $install.CommandLineExecutable import-docx --accept-text-loss $fixture $hwpxSource $fixtureDigest.Hash.ToLowerInvariant()
    if ($LASTEXITCODE) { throw 'Could not prepare the plain document fixture.' }
    foreach ($format in $Formats) {
        $source = [IO.Path]::ChangeExtension($hwpxSource,$format)
        if ($format -eq 'hwp') {
            $null = & $install.CommandLineExecutable convert $hwpxSource $source
            if ($LASTEXITCODE) { throw 'Could not prepare the HWP plain document fixture.' }
        }
        $originals += Get-FileHash -LiteralPath $source
        $inputCopy = Copy-TestFixture $source "dialog-input.$format"
        $originals += Get-FileHash -LiteralPath $inputCopy
        $output = [IO.Path]::Combine($scratch,"dialog-saved.$format")
        $canceled = [IO.Path]::Combine($scratch,"dialog-canceled.$format")
        $editor = Start-TestProcess $install.EditorExecutable @() $scratch
        try {
            $window = Wait-EditorWindow $editor 'Jueony'
            [JueonyPortableQa.Menu]::Invoke($window,'열기')
            $picker = Wait-EditorWindow $editor '문서 열기'
            Set-FilePickerPath $picker $inputCopy
            End-Dialog $picker 2
            $null = Wait-EditorWindow $editor 'Jueony'
            [JueonyPortableQa.Menu]::Invoke($window,'열기')
            $picker = Wait-EditorWindow $editor '문서 열기'
            Set-FilePickerPath $picker $inputCopy
            End-Dialog $picker 1
            $sourceTitle = "$([IO.Path]::GetFileName($inputCopy)) — Jueony"
            $window = Wait-EditorWindow $editor $sourceTitle
            if ($FileErrorProbe) { Assert-FileErrorDismissed $editor $window $format $sourceTitle }
            [JueonyPortableQa.Menu]::Invoke($window,'쪽 나누기')
            Assert-NoSaveAfterCancel $editor $window $canceled
            $null = Wait-EditorWindow $editor $sourceTitle
            Save-TestDocument $window $editor $output
            if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) { throw 'File dialog editor did not close normally.' }
        } finally { Stop-TestProcess $editor; $editor.Dispose() }
        $result = & $install.CommandLineExecutable inspect $output | ConvertFrom-Json
        if ($LASTEXITCODE -or $result.format -cne $format -or $result.page_count -ne 2) { throw 'Saved file failed installed CLI inspection or did not contain the added page break.' }
        Use-Editor $output { param($process,$window) Save-WindowEvidence $window "$format-saved-reopened" }
        "PASS $format native Open and Save As cancellation, separate saved file, CLI/GUI reopen and normal window exits."
    }
} elseif ($Mode -eq 'NewStyle') {
    $editor = Start-TestProcess $install.EditorExecutable @() $scratch
    try {
        $window = $editor.MainWindowHandle
        $deadline = [DateTime]::UtcNow.AddSeconds(12)
        while ($window -eq [IntPtr]::Zero) {
            if ($editor.HasExited -or [DateTime]::UtcNow -ge $deadline) { throw 'New document window unavailable.' }
            Start-Sleep -Milliseconds 100
            $editor.Refresh()
            $window = $editor.MainWindowHandle
        }
        Write-Host "New document window: $($editor.MainWindowTitle)"
        [OwnedEditorKeys]::Text($window,'ABC')
        Save-WindowEvidence $window 'new-style-typed'
        [JueonyPortableQa.Menu]::Invoke($window,'본문 찾기')
        $search = [IntPtr]::Zero
        $deadline = [DateTime]::UtcNow.AddSeconds(8)
        while ($search -eq [IntPtr]::Zero) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'Find dialog unavailable.' }
            Start-Sleep -Milliseconds 100
            $search = [OwnedEditorKeys]::FindTextDialog($editor.Id)
        }
        if (![JueonyPortableQa.Menu]::SetDialogText($search,1152,'B')) { throw 'Find field unavailable.' }
        [PdfReferenceList]::Click($search,1)
        Start-Sleep -Milliseconds 200
        End-Dialog $search 2
        Write-Host "Body search returned; command 1515 enabled=$([JueonyPortableQa.Menu]::IsCommandEnabled($window,1515))."
        Save-WindowEvidence $window 'new-style-selected'
        try {
            if ($StyleCommandOnly) {
                [JueonyPortableQa.Menu]::Invoke($window,'새 문단 스타일')
                Write-Host 'Control run posted style command 1515.'
            } else {
                Invoke-NativeDocumentMenu $window Edit '새 문단 스타일' 1515
                Write-Host 'Native menu mode verified and highlighted style item invoked.'
            }
            $dialog = Wait-EditorWindow $editor '새 문단 스타일'
        } catch {
            Save-WindowEvidence $window 'new-style-no-popup'
            throw
        }
        Save-WindowEvidence $dialog 'new-style-dialog'
        if ($SaveNewStyle) {
            $label = '설치 새 문서 스타일'
            Set-DialogValue $dialog $label
            $saved = [IO.Path]::Combine($scratch,'new-style.hwpx')
            Save-TestDocument $window $editor $saved
            Write-Host 'The installed GUI saved the new style as HWPX.'
            foreach ($format in $Formats) {
                $output = [IO.Path]::Combine($scratch,"new-style.$format")
                if ($format -eq 'hwp') {
                    $null = & $install.CommandLineExecutable convert $saved $output
                    if ($LASTEXITCODE) { throw 'The installed CLI could not convert the style document to HWP.' }
                    Write-Host 'The installed CLI produced the HWP reopen input.'
                }
                $inspection = & $install.CommandLineExecutable inspect $output
                if ($LASTEXITCODE -or ($inspection | ConvertFrom-Json).format -cne $format) { throw "Could not reopen $format style document." }
                $xmlCopy = $output
                if ($format -eq 'hwp') {
                    $xmlCopy = [IO.Path]::Combine($scratch,'new-style-from-hwp.hwpx')
                    $null = & $install.CommandLineExecutable convert $output $xmlCopy
                    if ($LASTEXITCODE) { throw 'Could not inspect style stored in HWP.' }
                }
                if (!(Read-HwpxEntry $xmlCopy 'Contents/header.xml').Contains($label) -or
                    !(Read-HwpxEntry $xmlCopy 'Contents/section0.xml').Contains('ABC')) {
                    throw "Saved $format document did not preserve the style and body."
                }
                $before = (Get-FileHash -LiteralPath $output).Hash
                Use-Editor $output { param($reopened,$reopenedWindow) Save-WindowEvidence $reopenedWindow "new-style-reopened-$format" }
                if ((Get-FileHash -LiteralPath $output).Hash -cne $before) { throw "Reopening changed the $format output." }
                "PASS $format reopened in the installed editor and retained the new style declaration and body."
            }
        } else { End-Dialog $dialog 2 }
        'PASS new paragraph style dialog opened.'
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
    $null = & "$run/kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
    'PASS installed package hashes preserved.'
    return
} elseif ($Mode -eq 'DocumentMenus') {
    $source = (Resolve-Path "$PSScriptRoot/fixtures/business-form.docx").Path
    $originals += Get-FileHash -LiteralPath $source
    $layoutHwpx = [IO.Path]::Combine($scratch,'layout.hwpx')
    $layoutHwp = [IO.Path]::Combine($scratch,'layout.hwp')
    $null = & $install.CommandLineExecutable import-docx --accept-text-loss $source $layoutHwpx $originals[0].Hash.ToLowerInvariant()
    if ($LASTEXITCODE) { throw 'Could not import the layout seed.' }
    $null = & $install.CommandLineExecutable convert $layoutHwpx $layoutHwp
    if ($LASTEXITCODE) { throw 'Could not prepare the HWP layout seed.' }
    $menus = @(
        @{ Top='File'; Label='홀수 쪽 단색 배경...'; Title='홀수 쪽 단색 배경'; Id=1525; Value='#CFE5FA' },
        @{ Top='File'; Label='짝수 쪽 단색 배경...'; Title='짝수 쪽 단색 배경'; Id=1526; Value='#EBCDB3' },
        @{ Top='Edit'; Label='문단 번호 설정...'; Title='문단 번호 설정'; Id=1524; Value='1:1' }
    )
    foreach ($format in $Formats) {
        $layout = [IO.Path]::Combine($scratch,"layout.$format")
        $field = (Resolve-Path "$fixtures/win32-input-field.$format").Path
        $originals += Get-FileHash -LiteralPath @($layout,$field)
        $output = [IO.Path]::Combine($scratch,"layout-edited.$format")
        Use-Editor $layout {
            param($editor,$window)
            foreach ($entry in $menus) {
                Invoke-NativeDocumentMenu $window $entry.Top $entry.Label $entry.Id
                $dialog = Wait-EditorWindow $editor $entry.Title
                Save-WindowEvidence $dialog "$format-$($entry.Id)-entry"
                Set-DialogValue $dialog $entry.Value
            }
            Save-TestDocument $window $editor $output
        }
        Use-Editor $output {
            param($editor,$window)
            foreach ($entry in $menus) {
                Invoke-NativeDocumentMenu $window $entry.Top $entry.Label $entry.Id
                $dialog = Wait-EditorWindow $editor $entry.Title
                $actual = [JueonyPortableQa.Menu]::DialogText($dialog,610)
                if ($actual -cne $entry.Value) { throw "$format $($entry.Title): expected $($entry.Value), read '$actual'." }
                Save-WindowEvidence $dialog "$format-$($entry.Id)-reopened"
                End-Dialog $dialog 2
                "PASS $format $($entry.Id) $($entry.Title) reopened with $actual."
            }
        }
        $fieldCopy = Copy-TestFixture $field "field.$format"
        $originals += Get-FileHash -LiteralPath $fieldCopy
        $fieldOutput = [IO.Path]::Combine($scratch,"field-edited.$format")
        Use-Editor $fieldCopy {
            param($editor,$window)
            [OwnedEditorKeys]::Right($window,2)
            Invoke-NativeDocumentMenu $window Edit '캐럿 위치의 누름틀 편집' 1557
            $dialog = Wait-EditorWindow $editor '누름틀 값 편집'
            if ([JueonyPortableQa.Menu]::DialogText($dialog,610) -cne '기존') { throw 'Unexpected input field source value.' }
            Set-DialogValue $dialog '새🙂'
            Save-TestDocument $window $editor $fieldOutput
        }
        Use-Editor $fieldOutput {
            param($editor,$window)
            [OwnedEditorKeys]::Right($window,2)
            Invoke-NativeDocumentMenu $window Edit '캐럿 위치의 누름틀 편집' 1557
            $dialog = Wait-EditorWindow $editor '누름틀 값 편집'
            if ([JueonyPortableQa.Menu]::DialogText($dialog,610) -cne '새🙂') { throw 'Edited field value did not survive reopening.' }
            Save-WindowEvidence $dialog "$format-1557-reopened"
            End-Dialog $dialog 2
            "PASS $format 1557 누름틀 reopened with 새🙂."
        }
        foreach ($saved in $output,$fieldOutput) {
            $inspection = & $install.CommandLineExecutable inspect $saved
            if ($LASTEXITCODE -or ($inspection | ConvertFrom-Json).format -cne $format) { throw "Unexpected saved format for '$saved'." }
        }
    }
} elseif ($Mode -eq 'Recovery') {
    $source = (Resolve-Path "$PSScriptRoot/fixtures/business-form.docx").Path
    $originals += Get-FileHash -LiteralPath $source
    $seed = [IO.Path]::Combine($scratch,'recovery-seed.hwpx')
    $null = & $install.CommandLineExecutable import-docx --accept-text-loss $source $seed $originals[0].Hash.ToLowerInvariant()
    if ($LASTEXITCODE) { throw 'Could not import the recovery seed.' }
    $seedDigest = Get-FileHash -LiteralPath $seed
    $originals += $seedDigest
    $seedHash = $seedDigest.Hash.ToLowerInvariant()
    $workspaces = (New-Item (Join-Path $profile 'Jueony/Workspaces') -ItemType Directory -Force).FullName
    $workspaceStore = Join-Path $workspaces 'workspaces.json'
    $snapshotRoot = Join-Path $profile 'Jueony/NativeRecovery'
    $snapshots = foreach ($id in 1,3) {
        $draft = [IO.Path]::Combine($scratch,"workspace-$id.hwpx")
        $null = & $install.CommandLineExecutable replace-copy --approve $seed $draft $seedHash 0 0 'CITE-48000 WORD-FIRST' "WORKSPACE-$id"
        if ($LASTEXITCODE) { throw "Could not prepare workspace $id recovery body." }
        if ($RecoveryFormat -eq 'hwp') {
            $hwpDraft = [IO.Path]::ChangeExtension($draft,'hwp')
            $null = & $install.CommandLineExecutable convert $draft $hwpDraft
            if ($LASTEXITCODE) { throw "Could not prepare HWP recovery snapshot for workspace $id." }
            $draft = $hwpDraft
        }
        $script:originals += Get-FileHash -LiteralPath $draft
        Write-RecoveryFixture (Join-Path $snapshotRoot "workspace-$id") $draft $id
    }
    foreach ($id in 1,3) {
        ('{"schema":1,"state":{"revision":1,"next_id":5,"active_workspace":ID,"workspaces":[{"id":1,"name":"합성 A","active_thread":2,"threads":[{"id":2,"title":"A","messages":[]}]},{"id":3,"name":"합성 B","active_thread":4,"threads":[{"id":4,"title":"B","messages":[]}]}]}}').Replace('ID',"$id") |
            Set-Content -LiteralPath $workspaceStore -Encoding utf8NoBOM
        $canceledEditor = Start-TestProcess $install.EditorExecutable @() $scratch
        try {
            End-Dialog (Wait-EditorWindow $canceledEditor 'Jueony 자동 복구') 2
            $null = Wait-EditorWindow $canceledEditor 'Jueony'
            if (!$canceledEditor.CloseMainWindow() -or !$canceledEditor.WaitForExit(5000) -or $canceledEditor.ExitCode -ne 0) {
                throw 'Canceled recovery editor did not close normally.'
            }
            if (Compare-Object $snapshots (Get-FileHash -LiteralPath $snapshots.Path) -Property Path,Hash) {
                throw 'Canceling recovery changed a snapshot.'
            }
        } finally { Stop-TestProcess $canceledEditor; $canceledEditor.Dispose() }
        $editor = Start-TestProcess $install.EditorExecutable @() $scratch
        try {
            $prompt = Wait-EditorWindow $editor 'Jueony 자동 복구'
            $owner = [JueonyPortableQa.Menu]::Owner($prompt)
            if ($owner -eq [IntPtr]::Zero) { throw 'Workspace recovery prompt has no owner.' }
            Save-WindowEvidence $prompt "workspace-$id-recovery-prompt"
            End-Dialog $prompt 6
            $output = [IO.Path]::Combine($scratch,"restored-workspace-$id.$RecoveryFormat")
            Assert-NoSaveAfterCancel $editor $owner ([IO.Path]::Combine($scratch,"recovery-canceled-$id.$RecoveryFormat"))
            Save-TestDocument $owner $editor $output
            $other = if ($id -eq 1) { 3 } else { 1 }
            $xml = $output
            if ($RecoveryFormat -eq 'hwp') {
                $xml = [IO.Path]::ChangeExtension($output,'hwpx')
                $null = & $install.CommandLineExecutable convert $output $xml
                if ($LASTEXITCODE) { throw 'Could not inspect the restored HWP body.' }
            }
            $body = Read-HwpxEntry $xml 'Contents/section0.xml'
            if (!$body.Contains("WORKSPACE-$id") -or $body.Contains("WORKSPACE-$other")) { throw 'Workspace recovery isolation failed.' }
            if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) { throw 'Recovery editor did not close normally.' }
            if (Compare-Object $snapshots (Get-FileHash -LiteralPath $snapshots.Path) -Property Path,Hash) { throw 'A seeded recovery snapshot changed.' }
            "PASS $RecoveryFormat workspace $id canceled recovery and save, then restored its own body; both snapshot hashes and normal exits verified."
        } finally { Stop-TestProcess $editor; $editor.Dispose() }
    }
} elseif ($Mode -eq 'Style') {
    if (!$StyleFixture) { $StyleFixture = "$root/build/nr25/main-837175fd/import-retry/docx.hwpx" }
    $source = (Resolve-Path -LiteralPath $StyleFixture).Path
    $originals = @(Get-FileHash -LiteralPath $source)
    $path = Copy-TestFixture $source 'style.hwpx'
    Use-Editor $path {
        param($editor,$window)
        [OwnedEditorKeys]::Move($window,0x27,3,$false)
        [OwnedEditorKeys]::Move($window,0x25,2,$true)
        if ([JueonyPortableQa.Menu]::CommandId($window,'새 문단 스타일') -ne 1515) { throw 'Unexpected style command ID.' }
        $enabled = [JueonyPortableQa.Menu]::IsCommandEnabled($window,1515)
        Write-Host "Style pre-command: ID=1515 enabled=$enabled foreground=$([OwnedEditorKeys]::IsForeground($window)); Right x3, Shift+Left x2."
        Save-WindowEvidence $window 'style-before-command'
        [JueonyPortableQa.Menu]::Invoke($window,'새 문단 스타일')
        try { $dialog = Wait-EditorWindow $editor '새 문단 스타일' }
        catch { Save-WindowEvidence $window 'style-after-command'; throw }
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
    $source = (Resolve-Path "$PSScriptRoot/fixtures/business-form.docx").Path
    $fixtureHash = Get-FileHash -LiteralPath $source
    $originals += $fixtureHash
    $hwpx = [IO.Path]::Combine($scratch,'form.hwpx')
    $null = & $install.CommandLineExecutable import-docx --accept-text-loss $source $hwpx $fixtureHash.Hash.ToLowerInvariant()
    if ($LASTEXITCODE) { throw 'Could not import the synthetic HWPX form.' }
    $hwp = "$scratch/form.hwp"
    $null = & $install.CommandLineExecutable convert $hwpx $hwp
    if ($LASTEXITCODE) { throw 'Could not prepare synthetic HWP form.' }
    foreach ($format in $Formats) {
        $path = "$scratch/form.$format"
        $before = (Get-FileHash -LiteralPath $path).Hash
        $output = [IO.Path]::Combine($scratch,"form-copy.$format")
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
            Write-Host "$format Shell save pre-command: filename helper returned success; foreground=$([OwnedEditorKeys]::IsForeground($save)); command=1."
            Save-WindowEvidence $save "$format-save-before-command"
            try { End-Dialog $save 1 }
            catch { Save-WindowEvidence $save "$format-save-after-command"; throw }
            $deadline = [DateTime]::UtcNow.AddSeconds(10)
            while (!(Test-Path -LiteralPath $output -PathType Leaf)) {
                if ([DateTime]::UtcNow -ge $deadline) {
                    Save-WindowEvidence $window "$format-editor-after-save"
                    throw 'Form copy not published.'
                }
                Start-Sleep -Milliseconds 100
            }
        } } finally {
            if ((Get-FileHash -LiteralPath $path).Hash -ne $before) { throw 'Form original changed.' }
            Write-Host "$format form original hash preserved."
        }
        $inspect = & $install.CommandLineExecutable inspect $output
        if ($LASTEXITCODE -or ($inspect|ConvertFrom-Json).format -cne $format -or
            (Get-FileHash -LiteralPath $path).Hash -ne $before) { throw 'Form output or original failed verification.' }
        $textCopy = $output
        if ($format -eq 'hwp') {
            $textCopy = [IO.Path]::Combine($scratch,'form-copy-reopened.hwpx')
            $null = & $install.CommandLineExecutable convert $output $textCopy
            if ($LASTEXITCODE) { throw 'Could not extract the reopened HWP form text.' }
        }
        $zip = [IO.Compression.ZipFile]::OpenRead($textCopy)
        try {
            $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
            try { $body = $reader.ReadToEnd() } finally { $reader.Dispose() }
            if (!$body.Contains('합성 승인 WORD-FIRST') -or !$body.Contains('합성 승인 WORD-LAST') -or
                $body.Contains('CITE-48000')) { throw 'Approved replacements missing from the reopened form.' }
        } finally { $zip.Dispose() }
        "PASS $format approved copy reopened with both replacements and original preserved."
    }
}
if (Compare-Object $originals (Get-FileHash -LiteralPath $originals.Path) -Property Path,Hash) { throw 'Fixture source changed.' }
$null = & "$run/kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
'PASS source and installed package hashes preserved.'
