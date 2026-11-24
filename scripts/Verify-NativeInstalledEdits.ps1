#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [ValidateSet('Table','Png','Style','CrossTab')][string]$Probe = 'Table',
    [switch]$Hwp,
    [string]$CliSha256
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tools = "$SourceRoot/scripts/native-verification"
foreach ($helper in @(
    @{path="$SourceRoot/scripts/test-native-editor-portable-install.ps1"; names=@('Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument')},
    @{path="$tools/Test-InstalledStoriesAndPicture.ps1"; names=@('End-Dialog')}
)) {
    $ast = [scriptblock]::Create((Get-Content -LiteralPath $helper.path -Raw)).Ast
    foreach ($name in $helper.names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        if (!$node) { throw "Missing helper $name" }
        . ([scriptblock]::Create($node.Extent.Text))
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$exe = (Resolve-Path (Join-Path $InstallDirectory 'jueony-editor-native.exe')).Path
if ((Get-FileHash -LiteralPath $exe).Hash -ne $EditorSha256) { throw 'Installed editor hash differs.' }
$scratch = (New-Item -ItemType Directory $ScratchDirectory).FullName
$extension = if ($Hwp) { 'hwp' } else { 'hwpx' }
if ($Hwp) {
    if ($Probe -eq 'Table') { throw 'The table join probe requires HWPX.' }
    $cli = Join-Path $InstallDirectory 'jueony-doc.exe'
    if (!$CliSha256 -or (Get-FileHash -LiteralPath $cli).Hash -ne $CliSha256) { throw 'Installed CLI hash differs.' }
}
Initialize-TestMenu
foreach ($file in 'Test-InstalledPdfReference.ps1','Test-InstalledStoriesAndPicture.ps1') {
    $source = Get-Content -LiteralPath (Join-Path $tools $file) -Raw
    Add-Type -TypeDefinition ([regex]::Match($source,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class ProbeEditMenu {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left, top, right, bottom; }
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32")] public static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    public static int[] Size(IntPtr window) {
        if (!GetWindowRect(window,out Rect rect)) throw new InvalidOperationException("Window size is unavailable.");
        return new[]{rect.right-rect.left,rect.bottom-rect.top};
    }
    [DllImport("user32")] static extern IntPtr GetMenu(IntPtr window);
    [DllImport("user32")] static extern IntPtr GetSubMenu(IntPtr menu, int index);
    [DllImport("user32")] static extern uint GetMenuState(IntPtr menu, uint item, uint flags);
    [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr w, uint m, IntPtr p, IntPtr l, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32")] static extern bool PostMessageW(IntPtr w, uint m, IntPtr p, IntPtr l);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("kernel32")] static extern uint GetCurrentThreadId();
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern IntPtr GetFocus();
    [DllImport("user32")] static extern bool AttachThreadInput(uint caller, uint target, bool attach);
    [DllImport("user32")] static extern bool GetKeyboardState(byte[] state);
    [DllImport("user32")] static extern bool SetKeyboardState(byte[] state);
    public static void PopupKey(IntPtr window, int key) {
        if (!PostMessageW(window, 0x100, (IntPtr)key, (IntPtr)1))
            throw new InvalidOperationException("Could not send a targeted popup key.");
    }
    public static void Text(IntPtr window, string text) {
        foreach (char character in text) {
            if (SendMessageTimeoutW(window, 0x102, (IntPtr)character, (IntPtr)1, 2, 1500, out _) == IntPtr.Zero)
                throw new InvalidOperationException("Could not send synthetic text.");
        }
    }
    public static void CtrlDigit(IntPtr window, int digit) {
        if (GetForegroundWindow() != window) throw new InvalidOperationException("The disposable editor is not foreground.");
        uint caller = GetCurrentThreadId(), target = GetWindowThreadProcessId(window, out _);
        if (target == 0 || !AttachThreadInput(caller, target, true))
            throw new InvalidOperationException("Could not attach to the disposable editor input queue.");
        try {
            if (GetFocus() != window || GetForegroundWindow() != window)
                throw new InvalidOperationException("The disposable editor is not the focused owner.");
            var previous = new byte[256];
            if (!GetKeyboardState(previous)) throw new InvalidOperationException("Could not read the attached keyboard state.");
            var modified = (byte[])previous.Clone();
            modified[0x11] |= 0x80;
            if (!SetKeyboardState(modified)) throw new InvalidOperationException("Could not set Control in the attached queue.");
            try { Key(window, digit); }
            finally { SetKeyboardState(previous); }
        } finally { AttachThreadInput(caller, target, false); }
    }
    public static void Key(IntPtr window, int key) {
        if (SendMessageTimeoutW(window, 0x100, (IntPtr)key, (IntPtr)1, 2, 1500, out _) == IntPtr.Zero)
            throw new InvalidOperationException("Could not send test key to the editor.");
    }
    public static bool Enabled(IntPtr window, uint id) {
        var menu = GetSubMenu(GetMenu(window), 1);
        if (menu == IntPtr.Zero || SendMessageTimeoutW(window, 0x117, menu, (IntPtr)1, 2, 1500, out _) == IntPtr.Zero)
            throw new InvalidOperationException("Could not refresh the Edit menu.");
        uint state = GetMenuState(menu, id, 0);
        return state != uint.MaxValue && (state & 3) == 0;
    }
}
'@
$localHelper = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Verify-NativeInstalledLocalMenuEntry.ps1') -Raw
Add-Type -TypeDefinition ([regex]::Match($localHelper,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
function Select-BodyText($Editor,[IntPtr]$Window,[string]$Text) {
    [JueonyPortableQa.Menu]::Invoke($Window,'본문 찾기')
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    do {
        $dialog = [InstalledLocalMenu]::FindSearch($Editor.Id)
        if ($dialog -ne [IntPtr]::Zero) { break }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The editor did not open its find dialog.' }
        Start-Sleep -Milliseconds 100
    } while ($true)
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window -or ![JueonyPortableQa.Menu]::SetDialogText($dialog,1152,$Text) -or
        ![InstalledLocalMenu]::ClickButton($dialog,1)) { throw 'Could not search the synthetic text.' }
    End-Dialog $dialog 2
}
function Use-Document([string]$Path,[scriptblock]$Action) {
    $editor = Start-TestProcess $exe @($Path) $scratch
    try {
        $window = Wait-EditorWindow $editor "$([IO.Path]::GetFileName($Path)) — Jueony"
        & $Action $editor $window
        $editor.Refresh()
        if ((!$editor.HasExited -and (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000))) -or $editor.ExitCode) {
            throw 'Editor did not close normally.'
        }
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
}
function Find-EditTarget([IntPtr]$Window,[uint32]$Command) {
    foreach ($y in 66..260 | Where-Object { $_ % 3 -eq 0 }) {
        foreach ($x in 148,124,181) {
            [PictureHit]::Select($Window,$x,$y)
            if ([ProbeEditMenu]::Enabled($Window,$Command)) { return "$x,$y" }
        }
    }
    throw "No valid target for Edit command $Command."
}
function Answer-Edit($Editor,[IntPtr]$Window,[int]$Command,[string]$Title,[int]$Button) {
    [JueonyPortableQa.Menu]::Command($Window,$Command)
    $dialog = Wait-EditorWindow $Editor $Title
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window) { throw "Wrong owner for $Title" }
    End-Dialog $dialog $Button
}
function Save-ProbeWindow([IntPtr]$Window,[string]$Name) {
    $size = [ProbeEditMenu]::Size($Window)
    $image = [Drawing.Bitmap]::new($size[0],$size[1])
    try {
        $graphics = [Drawing.Graphics]::FromImage($image)
        try {
            $dc = $graphics.GetHdc()
            try { if (![ProbeEditMenu]::PrintWindow($Window,$dc,2)) { return } } finally { $graphics.ReleaseHdc($dc) }
        } finally { $graphics.Dispose() }
        $image.Save((Join-Path $scratch $Name),[Drawing.Imaging.ImageFormat]::Png)
    } finally { $image.Dispose() }
}
function Get-InspectionCopy([string]$Path) {
    if ([IO.Path]::GetExtension($Path) -ne '.hwp') { return $Path }
    $hash = (Get-FileHash -LiteralPath $Path).Hash
    $report = & $cli inspect $Path | ConvertFrom-Json
    if ($LASTEXITCODE -or $report.format -cne 'hwp') { throw "Native CLI could not inspect HWP: $Path" }
    $converted = Join-Path $scratch "$([IO.Path]::GetFileNameWithoutExtension($Path))-inspection.hwpx"
    if (!(Test-Path -LiteralPath $converted)) {
        $null = & $cli convert $Path $converted
        if ($LASTEXITCODE -or !(Test-Path -LiteralPath $converted)) { throw "Native CLI could not read HWP into the inspection copy: $Path" }
    }
    if ((Get-FileHash -LiteralPath $Path).Hash -ne $hash) { throw 'CLI inspection changed its HWP input.' }
    $converted
}
function Get-Section([string]$Path) {
    $Path = Get-InspectionCopy $Path
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
        try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
}
function Get-TableRows([string]$Path) {
    $xml = Get-Section $Path
    $tables = $xml.SelectNodes('//*[local-name()="tbl"]')
    $rows = @($tables | ForEach-Object { $_.rowCnt }) -join ','
    if (!$xml.DocumentElement.InnerText.Contains('인접 본문') -or !$xml.DocumentElement.InnerText.Contains('뒤🦀')) {
        throw "Synthetic table content was lost: $Path"
    }
    $rows
}
$fixtures = "$SourceRoot/apps/editor-native/tests/fixtures"
if ($Probe -eq 'Table') {
    $source = Get-FileHash -LiteralPath "$fixtures/a048-exact-split.hwpx"
    $inputCopy = Join-Path $scratch 'table-source.hwpx'
    [IO.File]::Copy($source.Path,$inputCopy)
    $pair = Join-Path $scratch 'pair.hwpx'
    $canceled = Join-Path $scratch 'canceled.hwpx'
    $joined = Join-Path $scratch 'joined.hwpx'
    $undone = Join-Path $scratch 'undone.hwpx'
    Use-Document $inputCopy {
        param($editor,$window)
        "Synthetic row split target $(Find-EditTarget $window 1781)"
        Answer-Edit $editor $window 1781 '표 나누기' 6
        Save-TestDocument $window $editor $pair
    }
    $pairHash = (Get-FileHash $pair).Hash
    if ((Get-TableRows $pair) -ne '1,1') { throw 'Synthetic pair was not created.' }
    Use-Document $pair {
        param($editor,$window)
        "Compatible join target $(Find-EditTarget $window 1782)"
        Answer-Edit $editor $window 1782 '다음 표 붙이기' 7
        Save-TestDocument $window $editor $canceled
        if ((Get-TableRows $canceled) -ne '1,1') { throw 'Cancel did not preserve both tables.' }
        "PASS A049 cancel retained both one-row tables."
        $null = Find-EditTarget $window 1782
        Answer-Edit $editor $window 1782 '다음 표 붙이기' 6
        Save-TestDocument $window $editor $joined
        if ((Get-TableRows $joined) -ne '2') { throw 'Approved join did not produce one two-row table.' }
        [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
        Save-TestDocument $window $editor $undone
        if ((Get-TableRows $undone) -ne '1,1') { throw 'One Undo did not restore both tables.' }
        'PASS A049 approval joined the tables and one Undo restored the pair.'
    }
    foreach ($output in $canceled,$joined,$undone) {
        $hash = (Get-FileHash $output).Hash
        Use-Document $output {}
        if ((Get-FileHash $output).Hash -ne $hash) { throw 'Reopening changed the saved copy.' }
        "PASS reopened $([IO.Path]::GetFileName($output)) SHA-256 $hash"
    }
    if ((Get-FileHash $pair).Hash -ne $pairHash -or (Get-FileHash $inputCopy).Hash -ne $source.Hash -or
        (Get-FileHash $source.Path).Hash -ne $source.Hash) { throw 'A protected synthetic input changed.' }
}
if ($Probe -in 'Png','CrossTab') {
    $crossTab = $Probe -eq 'CrossTab'
    if ($crossTab) {
        $workspaceDirectory = (New-Item -ItemType Directory (Join-Path $profile 'Jueony/Workspaces') -Force).FullName
        $workspaceSnapshot = Join-Path $workspaceDirectory 'workspaces.json'
        '{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 업무","active_thread":2,"threads":[{"id":2,"title":"합성 채팅","messages":[]}]}]}}' |
            Set-Content -LiteralPath $workspaceSnapshot -Encoding utf8NoBOM
        $crossTabProfileHash = (Get-FileHash -LiteralPath $workspaceSnapshot).Hash
    }
    $inputCopy = Join-Path $scratch "body-source.$extension"
    $blankOutput = if ($Hwp) { Join-Path $scratch 'two-paragraph-seed.hwpx' } else { $inputCopy }
    $blank = Start-TestProcess $exe @() $scratch
    try {
        $window = Wait-EditorWindow $blank 'Jueony'
        if ($crossTab) {
            [ProbeEditMenu]::Text($window,'합성 표지')
            [JueonyPortableQa.Menu]::Invoke($window,'쪽 나누기')
            Start-Sleep -Milliseconds 200
        }
        [ProbeEditMenu]::Text($window,'앞쪽 합성')
        [JueonyPortableQa.Menu]::Invoke($window,'쪽 나누기')
        Start-Sleep -Milliseconds 200
        [ProbeEditMenu]::Text($window,'총사업비 뒤쪽 합성')
        Save-TestDocument $window $blank $blankOutput
        $blank.Refresh()
        if (!$blank.CloseMainWindow() -or !$blank.WaitForExit(5000) -or $blank.ExitCode) { throw 'Synthetic seed editor did not close normally.' }
    } finally { Stop-TestProcess $blank; $blank.Dispose() }
    if ($Hwp) {
        $null = & $cli convert $blankOutput $inputCopy
        if ($LASTEXITCODE -or !(Test-Path -LiteralPath $inputCopy)) { throw 'Could not construct the synthetic HWP seed.' }
    }
    $inputHash = (Get-FileHash $inputCopy).Hash
    $seedCount = if ($crossTab) { 3 } else { 2 }
    if ((Get-Section $inputCopy).SelectNodes('//*[local-name()="sec"]/*[local-name()="p"]').Count -ne $seedCount) {
        throw "Expected $seedCount synthetic body paragraphs."
    }
    Add-Type -AssemblyName System.Drawing
    $imageFile = Join-Path $scratch 'synthetic.png'
    $bitmap = [Drawing.Bitmap]::new(20,16)
    try {
        for ($x = 0; $x -lt 20; $x++) {
            for ($y = 0; $y -lt 16; $y++) { $bitmap.SetPixel($x,$y,[Drawing.Color]::FromArgb($x*10,$y*15,128)) }
        }
        $bitmap.Save($imageFile,[Drawing.Imaging.ImageFormat]::Png)
    } finally { $bitmap.Dispose() }
    $baseline = Join-Path $scratch "inline.$extension"
    $after = Join-Path $scratch "inline-copied.$extension"
    $canceled = Join-Path $scratch "inline-canceled.$extension"
    $undone = Join-Path $scratch "inline-undone.$extension"
    Use-Document $inputCopy {
        param($editor,$window)
        Select-BodyText $editor $window '앞쪽 합성'
        [ProbeEditMenu]::Key($window,39)
        [JueonyPortableQa.Menu]::Command($window,1030)
        $dialog = Wait-EditorWindow $editor '삽입할 PNG 그림 선택'
        if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $window -or ![JueonyPortableQa.Menu]::SetFilename($dialog,$imageFile)) {
            throw 'Owned PNG picker did not accept the synthetic path.'
        }
        [JueonyPortableQa.Menu]::Command($dialog,1)
        $deadline = [DateTime]::UtcNow.AddSeconds(8)
        while ([InstalledLocalMenu]::IsWindow($dialog)) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'PNG picker stayed open.' }
            Start-Sleep -Milliseconds 100
        }
        Save-TestDocument $window $editor $baseline
    }
    $before = Get-Section $baseline
    $origin = $before.SelectNodes('//*[local-name()="p"][*[local-name()="run"]/*[local-name()="pic"]]')
    if ($origin.Count -ne 1) { throw 'PNG seed did not save as an inline paragraph picture.' }
    'PASS inserted one synthetic inline PNG through the regular file picker.'
    $baselineHash = (Get-FileHash $baseline).Hash
    $destination = Join-Path $scratch "target.$extension"
    if ($crossTab) { [IO.File]::Copy($inputCopy,$destination) }
    Use-Document $baseline {
        param($editor,$window)
        if ($crossTab) {
            [JueonyPortableQa.Menu]::Invoke($window,'다음 쪽')
            Start-Sleep -Milliseconds 300
            Save-ProbeWindow $window 'transfer-source-page.png'
        }
        $picture = $false
        foreach ($y in @(136,140,144,132,128,148,152,156,160,164,168,172,176,124,120,116,112,108,104,100,96)) {
            foreach ($x in 156,162,168,174,180,186,192,198,204) {
                [PictureHit]::Select($window,$x,$y)
                [JueonyPortableQa.Menu]::Invoke($window,'그림 크기 속성')
                Start-Sleep -Milliseconds 60
                $dialog = [JueonyPortableQa.Menu]::FindWindow($editor.Id,'그림 크기 속성')
                if ($dialog -ne [IntPtr]::Zero) {
                    End-Dialog $dialog 2
                    $picture = @($x,$y)
                    "Selected the inline picture at $x,$y."
                    break
                }
            }
            if ($picture) { break }
        }
        if (!$picture) { throw 'Could not select the inserted picture.' }
        [PictureHit]::Select($window,$picture[0],$picture[1])
        if ($crossTab) {
            [JueonyPortableQa.Menu]::Command($window,1627)
            [JueonyPortableQa.Menu]::Command($window,1057)
            $picker = Wait-EditorWindow $editor '문서 열기'
            if ([JueonyPortableQa.Menu]::Owner($picker) -ne $window -or ![JueonyPortableQa.Menu]::SetFilename($picker,$destination)) {
                throw 'Could not open the synthetic target in the same window.'
            }
            [JueonyPortableQa.Menu]::Command($picker,1)
            if ((Wait-EditorWindow $editor "target.$extension — Jueony") -ne $window -or [JueonyPortableQa.Menu]::TabCount($window) -ne 2) {
                throw 'The synthetic source and target did not share a two-tab editor.'
            }
            Select-BodyText $editor $window '총사업비 뒤쪽 합성'
            [ProbeEditMenu]::Key($window,39)
            foreach ($action in 7,6) {
                [JueonyPortableQa.Menu]::Command($window,1628)
                $review = Wait-EditorWindow $editor '다른 문서 끝에 본문과 PNG 붙이기'
                $description = [JueonyPortableQa.Menu]::DialogText($review,65535)
                if ([JueonyPortableQa.Menu]::Owner($review) -ne $window -or
                    !$description.Contains("원본 탭: inline.$extension") -or !$description.Contains("대상 탭: target.$extension")) {
                    throw 'The cross-tab review did not bind the exact source and target labels.'
                }
                End-Dialog $review $action
            }
            Save-TestDocument $window $editor $after
            [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
            Save-TestDocument $window $editor $undone
            return
        }
        [JueonyPortableQa.Menu]::Command($window,1625)
        Start-Sleep -Milliseconds 250
        Save-ProbeWindow $window 'capture-status.png'
        Select-BodyText $editor $window '총사업비'
        [PictureHit]::Select($window,150,136)
        try { Answer-Edit $editor $window 1626 '본문 PNG 붙여넣기' 7 } catch {
            Save-ProbeWindow $window 'paste-status.png'
            throw
        }
        if ($Hwp) {
            Save-TestDocument $window $editor $canceled
            if ((Get-Section $canceled).SelectNodes('//*[local-name()="pic"]').Count -ne 1) { throw 'PNG cancellation changed picture count.' }
            'PASS HWP PNG cancellation saved with one picture.'
        }
        Answer-Edit $editor $window 1626 '본문 PNG 붙여넣기' 6
        Save-TestDocument $window $editor $after
        if ($Hwp) {
            [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
            Save-TestDocument $window $editor $undone
            if ((Get-Section $undone).DocumentElement.InnerText -cne $before.DocumentElement.InnerText -or
                (Get-Section $undone).SelectNodes('//*[local-name()="pic"]').Count -ne 1) { throw 'One Undo did not restore the HWP body and picture count.' }
            'PASS HWP PNG one Undo restored one picture and original body text.'
        }
    }
    $xml = Get-Section $after
    if ($crossTab) {
        $paragraphs = $xml.SelectNodes('//*[local-name()="sec"]/*[local-name()="p"]')
        $inserted = $paragraphs[$paragraphs.Count-1]
        $picture = $inserted.SelectSingleNode('./*[local-name()="run"]/*[local-name()="pic"]')
        $originalPicture = $before.SelectSingleNode('//*[local-name()="pic"]')
        $ref = $picture.SelectSingleNode('.//*[@binaryItemIDRef]').binaryItemIDRef
        if ($paragraphs.Count -ne 4 -or $inserted.pageBreak -ne '1' -or $inserted.InnerText -cne '앞쪽 합성' -or
            $picture.SelectSingleNode('./*[local-name()="sz"]').OuterXml -cne $originalPicture.SelectSingleNode('./*[local-name()="sz"]').OuterXml) {
            throw 'Transfer result has unexpected text, page break, or PNG dimensions.'
        }
        $zip = [IO.Compression.ZipFile]::OpenRead((Get-InspectionCopy $after))
        try {
            $item = @($zip.Entries | Where-Object FullName -like "BinData/$ref.*")
            if ($item.Count -ne 1) { throw 'Transferred PNG payload was missing.' }
            $stream = $item[0].Open()
            try {
                if ((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath $imageFile).Hash) { throw 'Transferred PNG bytes differ.' }
            } finally { $stream.Dispose() }
        } finally { $zip.Dispose() }
        $undoneXml = Get-Section $undone
        if ($undoneXml.SelectNodes('//*[local-name()="p"]').Count -ne 3 -or
            $undoneXml.SelectNodes('//*[local-name()="pic"]').Count -ne 0 -or
            $undoneXml.DocumentElement.InnerText -cne (Get-Section $inputCopy).DocumentElement.InnerText) {
            throw 'One Undo did not restore the original target text and page structure.'
        }
        foreach ($copy in $after,$undone) {
            $hash = (Get-FileHash -LiteralPath $copy).Hash
            Use-Document $copy {}
            if ((Get-FileHash -LiteralPath $copy).Hash -ne $hash) { throw 'Reopening changed a transfer save copy.' }
            "PASS reopened $([IO.Path]::GetFileName($copy)) SHA-256 $hash."
        }
        if ((Get-FileHash -LiteralPath $baseline).Hash -ne $baselineHash -or
            (Get-FileHash -LiteralPath $inputCopy).Hash -ne $inputHash -or
            (Get-FileHash -LiteralPath $destination).Hash -ne $inputHash -or
            (Get-FileHash -LiteralPath $workspaceSnapshot).Hash -ne $crossTabProfileHash) { throw 'Protected transfer input or workspace changed.' }
        'PASS G063 approved only one cross-tab append after cancel, then one Undo restored the target. Both input files and workspace stayed byte-identical.'
        return
    }
    $paragraphs = $xml.SelectNodes('//*[local-name()="p"][*[local-name()="run"]/*[local-name()="pic"]]')
    if ($paragraphs.Count -ne 2 -or !$paragraphs[1].InnerText.Contains('총사업비')) { throw 'The copy was not in the other body paragraph.' }
    $pictures = $xml.SelectNodes('//*[local-name()="pic"]')
    $sizes = @($pictures | ForEach-Object { $_.SelectSingleNode('./*[local-name()="sz"]').OuterXml })
    if ($pictures.Count -ne 2 -or $sizes[0] -cne $sizes[1]) { throw 'The two picture sizes differ.' }
    $refs = @($pictures | ForEach-Object { $_.SelectSingleNode('.//*[@binaryItemIDRef]').binaryItemIDRef })
    $zip = [IO.Compression.ZipFile]::OpenRead((Get-InspectionCopy $after))
    try {
        $imageHash = (Get-FileHash $imageFile).Hash
        foreach ($ref in $refs) {
            $bin = @($zip.Entries | Where-Object FullName -like "BinData/$ref.*")
            if ($bin.Count -ne 1) { throw "Could not resolve archived picture $ref." }
            $stream = $bin[0].Open()
            try { if ((Get-FileHash -InputStream $stream).Hash -ne $imageHash) { throw 'Picture bytes differ.' } }
            finally { $stream.Dispose() }
        }
    } finally { $zip.Dispose() }
    $sha = (Get-FileHash $after).Hash
    Use-Document $after {}
    if ($Hwp) {
        foreach ($file in $canceled,$undone) {
            $fileHash = (Get-FileHash $file).Hash
            Use-Document $file {}
            if ((Get-FileHash $file).Hash -ne $fileHash) { throw "Reopen changed $file." }
            "PASS reopened $([IO.Path]::GetFileName($file)) SHA-256 $fileHash"
        }
    }
    if ((Get-FileHash $after).Hash -ne $sha -or (Get-FileHash $baseline).Hash -ne $baselineHash -or
        (Get-FileHash $inputCopy).Hash -ne $inputHash) { throw 'Protected PNG input or reopened copy changed.' }
    "PASS PNG cancel retained the capture, approval produced one additional same-size same-byte picture in another paragraph, and GUI reopened SHA-256 $sha."
}
if ($Probe -eq 'Style') {
    $source = Get-FileHash -LiteralPath "$SourceRoot/fixtures/rag-evaluation/temporary/temporary-service-meeting-20261012.$extension"
    $inputCopy = Join-Path $scratch "style-source.$extension"
    [IO.File]::Copy($source.Path,$inputCopy)
    $profileDirectory = (New-Item -ItemType Directory (Join-Path $profile 'Jueony/Workspaces') -Force).FullName
    $workspace = Join-Path $profileDirectory 'workspaces.json'
    '{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 업무","active_thread":2,"threads":[{"id":2,"title":"합성 채팅","messages":[]}]}]}}' |
        Set-Content -LiteralPath $workspace -Encoding utf8NoBOM
    $workspaceHash = (Get-FileHash $workspace).Hash
    $seed = Join-Path $scratch "style-seed.$extension"
    $applied = Join-Path $scratch "style-applied.$extension"
    $canceled = Join-Path $scratch "style-canceled.$extension"
    $undone = Join-Path $scratch "style-undone.$extension"
    Use-Document $inputCopy {
        param($editor,$window)
        Select-BodyText $editor $window '총사업비'
        [JueonyPortableQa.Menu]::Invoke($window,'새 문단 스타일')
        $dialog = Wait-EditorWindow $editor '새 문단 스타일'
        if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $window -or
            ![JueonyPortableQa.Menu]::SetDialogText($dialog,610,'합성 번호 서식')) { throw 'Could not enter the synthetic style name.' }
        End-Dialog $dialog 1
        Save-TestDocument $window $editor $seed
    }
    $before = Get-Section $seed
    $originalParagraph = $before.SelectSingleNode('//*[local-name()="sec"]/*[local-name()="p"][contains(.,"총사업비")]')
    if (!$originalParagraph) { throw 'Synthetic target paragraph was unavailable.' }
    $seedHash = (Get-FileHash $seed).Hash
    $styleZip = [IO.Compression.ZipFile]::OpenRead((Get-InspectionCopy $seed))
    try {
        $reader = [IO.StreamReader]::new($styleZip.GetEntry('Contents/header.xml').Open())
        try { $header = [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $styleZip.Dispose() }
    $style = $header.SelectSingleNode('//*[local-name()="style" and @name="합성 번호 서식"]')
    if (!$style -or $originalParagraph.styleIDRef -ceq $style.id) { throw 'Synthetic custom style or baseline assignment is incorrect.' }
    Use-Document $seed {
        param($editor,$window)
        Select-BodyText $editor $window '총사업비'
        $answers = if ($Hwp) { @(7,6) } else { @(6) }
        foreach ($answer in $answers) {
            [JueonyPortableQa.Menu]::Command($window,1637)
            $dialog = Wait-EditorWindow $editor '사용자 스타일 번호 배정'
            if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $window -or ![JueonyPortableQa.Menu]::SetDialogText($dialog,610,'2')) {
                throw 'Could not enter the synthetic shortcut digit.'
            }
            End-Dialog $dialog 1
            Start-Sleep -Milliseconds 250
            foreach ($key in 38,38,13) { [ProbeEditMenu]::PopupKey($window,$key) }
            $confirm = Wait-EditorWindow $editor '사용자 스타일 번호 확인'
            if ([JueonyPortableQa.Menu]::Owner($confirm) -ne $window) { throw 'Wrong style confirmation owner.' }
            $description = [JueonyPortableQa.Menu]::DialogText($confirm,65535)
            if ($description -notlike '*Ctrl+2*합성 번호 서식*') { throw "Unexpected style confirmation: $description" }
            End-Dialog $confirm $answer
            if ($answer -eq 7) {
                Save-TestDocument $window $editor $canceled
                $paragraph = (Get-Section $canceled).SelectSingleNode('//*[local-name()="sec"]/*[local-name()="p"][contains(.,"총사업비")]')
                if (!$paragraph -or $paragraph.styleIDRef -cne $originalParagraph.styleIDRef -or $paragraph.InnerText -cne $originalParagraph.InnerText) {
                    throw 'HWP style cancellation changed the target paragraph.'
                }
                'PASS HWP N013 cancellation preserved the original style and text.'
                Select-BodyText $editor $window '총사업비'
            }
        }
        'PASS N013 confirmed Ctrl+2 to the synthetic named style.'
        [ProbeEditMenu]::CtrlDigit($window,50)
        Save-TestDocument $window $editor $applied
        if ($Hwp) {
            [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
            Save-TestDocument $window $editor $undone
            $paragraph = (Get-Section $undone).SelectSingleNode('//*[local-name()="sec"]/*[local-name()="p"][contains(.,"총사업비")]')
            if (!$paragraph -or $paragraph.styleIDRef -cne $originalParagraph.styleIDRef -or $paragraph.InnerText -cne $originalParagraph.InnerText) {
                throw 'One HWP Undo did not restore the original style and text.'
            }
            'PASS HWP N013 one Undo restored the original style and text.'
        }
    }
    $after = Get-Section $applied
    $edited = $after.SelectSingleNode('//*[local-name()="sec"]/*[local-name()="p"][contains(.,"총사업비")]')
    if (!$edited -or $edited.styleIDRef -cne $style.id -or $edited.InnerText -cne $originalParagraph.InnerText) {
        throw 'Ctrl+2 did not apply the named paragraph style with text preserved.'
    }
    $hash = (Get-FileHash $applied).Hash
    Use-Document $applied {}
    if ($Hwp) {
        foreach ($file in $canceled,$undone) {
            $fileHash = (Get-FileHash $file).Hash
            Use-Document $file {}
            if ((Get-FileHash $file).Hash -ne $fileHash) { throw "Reopen changed $file." }
            "PASS reopened $([IO.Path]::GetFileName($file)) SHA-256 $fileHash"
        }
    }
    if ((Get-FileHash $applied).Hash -ne $hash -or (Get-FileHash $seed).Hash -ne $seedHash -or
        (Get-FileHash $inputCopy).Hash -ne $source.Hash -or (Get-FileHash $source.Path).Hash -ne $source.Hash -or
        (Get-FileHash $workspace).Hash -ne $workspaceHash) { throw 'A protected style input, workspace, or output changed.' }
    "PASS N013 Ctrl+2 applied style ID $($style.id) with text preserved and GUI reopened SHA-256 $hash."
}
