#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [Parameter(Mandatory)][ValidateSet('Gallery','Candidate','Pdf')][string]$Probe,
    [string]$WorkspaceCliSha256,
    [string]$PdfInfo
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
foreach ($item in @(
    @{ file="$SourceRoot/scripts/test-native-editor-portable-install.ps1"; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument' },
    @{ file="$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"; names=@('End-Dialog') },
    @{ file="$PSScriptRoot/Verify-NativeInstalledEdits.ps1"; names='Select-BodyText','Use-Document','Get-Section','Get-InspectionCopy' }
)) {
    $ast = [scriptblock]::Create((Get-Content -LiteralPath $item.file -Raw)).Ast
    foreach ($name in $item.names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        if (!$node) { throw "Missing verification helper: $name." }
        . ([scriptblock]::Create($node.Extent.Text))
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$exe = (Resolve-Path -LiteralPath (Join-Path $InstallDirectory 'jueony-editor-native.exe')).Path
if ((Get-FileHash -LiteralPath $exe).Hash -ne $EditorSha256) { throw 'Installed editor hash differs.' }
$scratch = (New-Item -ItemType Directory $ScratchDirectory).FullName
Initialize-TestMenu
foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1","$PSScriptRoot/Verify-NativeInstalledLocalMenuEntry.ps1") {
    $text = Get-Content -LiteralPath $file -Raw
    Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PreviewControls {
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport("user32", EntryPoint="GetWindowLongW")] static extern int GetWindowLong(IntPtr window, int index);
    public static bool ReadOnlyTextWithoutApply(IntPtr dialog, int id) {
        var text = GetDlgItem(dialog,id);
        return text != IntPtr.Zero && (GetWindowLong(text,-16) & 0x800) != 0 && GetDlgItem(dialog,1) == IntPtr.Zero;
    }
}
'@
function Select-File($Editor,[IntPtr]$Owner,[string]$Title,[string]$Path) {
    $dialog = Wait-EditorWindow $Editor $Title
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Owner) { throw "Wrong owner for $Title." }
    if (!$Path) {
        End-Dialog $dialog 2
        return
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while (![JueonyPortableQa.Menu]::SetFilename($dialog,$Path)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "Filename field unavailable in $Title." }
        Start-Sleep -Milliseconds 100
    }
    [JueonyPortableQa.Menu]::Command($dialog,1)
}
$fixtureRoot = "$SourceRoot/apps/editor-native/tests/fixtures"
$fixture = if ($Probe -eq 'Pdf') { "$fixtureRoot/win32-point-memo.hwpx" } else {
    "$SourceRoot/fixtures/rag-evaluation/temporary/temporary-service-meeting-20261012.hwpx"
}
$original = Get-FileHash -LiteralPath $fixture
$document = Join-Path $scratch 'verified.hwpx'
[IO.File]::Copy($original.Path,$document)
$protected = @($original,(Get-FileHash -LiteralPath $document))
if ($Probe -ne 'Pdf') {
    $workspaces = (New-Item -ItemType Directory (Join-Path $profile 'Jueony/Workspaces') -Force).FullName
    $state = Join-Path $workspaces 'workspaces.json'
    $chat = @{id=2; title='합성 채팅'; messages=@()}
    if ($Probe -eq 'Candidate') {
        $chat.model_settings = @{version=1; workspace=1; thread=2; provider='open_ai'; model='gpt-4.1-mini'}
    }
    @{schema=1; state=@{revision=1; next_id=3; active_workspace=1; workspaces=@(
        @{id=1; name='합성 업무'; active_thread=2; threads=@($chat)}
    )}} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $state -Encoding utf8NoBOM
    $protected += Get-FileHash -LiteralPath $state
}
if ($Probe -eq 'Candidate') {
    Use-Document $document {
        param($editor,$window)
        Select-BodyText $editor $window '총사업비'
        [JueonyPortableQa.Menu]::Command($window,1702)
        $input = Wait-EditorWindow $editor 'OpenAI 요청'
        if ([JueonyPortableQa.Menu]::Owner($input) -ne $window -or
            [JueonyPortableQa.Menu]::DialogText($input,100) -cne 'gpt-4.1-mini' -or
            ![JueonyPortableQa.Menu]::SetDialogText($input,101,'synthetic-only-no-network')) { throw 'Synthetic OpenAI request dialog differed.' }
        if (![InstalledLocalMenu]::ClickButton($input,1)) { throw 'Could not continue to local network disclosure.' }
        $review = Wait-EditorWindow $editor 'OpenAI 외부 전송 확인'
        if ([JueonyPortableQa.Menu]::Owner($review) -ne $window -or
            [JueonyPortableQa.Menu]::DialogText($review,107) -cne 'https://api.openai.com/v1/responses' -or
            [JueonyPortableQa.Menu]::DialogText($review,106) -notmatch '총사업비\s*$') { throw 'External review did not show the exact selected text and destination.' }
        End-Dialog $review 2
        'PASS G086 installed request and external consent opened; canceled at consent with synthetic key.'
    }
    if (Test-Path -LiteralPath (Join-Path $profile 'Jueony/ModelCredentials')) { throw 'Cancellation created a credential directory.' }
}
if ($Probe -eq 'Gallery') {
    $cli = Join-Path $InstallDirectory 'jueony-workspace.exe'
    if ((Get-FileHash -LiteralPath $cli).Hash -ne $WorkspaceCliSha256) { throw 'Installed workspace CLI hash differs.' }
    $target = (Get-Section $document).SelectSingleNode('//*[local-name()="sec"]/*[local-name()="p"][contains(.,"총사업비")]')
    $zip = [IO.Compression.ZipFile]::OpenRead($document)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/header.xml').Open())
        try { $header = [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
    $style = $header.SelectSingleNode("//*[local-name()='style' and @id='$($target.styleIDRef)']")
    if (!$style) { throw 'Fixture paragraph declaration was unavailable.' }
    $gallery = Join-Path $scratch 'gallery.json'
    @{
        format='jueony-style-gallery-profile'; version=1; id='test.institution'; name='합성 기관 보고서'; organization='합성 기관'
        gallery=@(@{id='report'; label='보고서'; package=@{format='jueony-styles'; version=1; styles=@(@{
            name=[string]$style.name; englishName='AgencyTitle'; type=0; next=0
            char=@{
                fontFamilies=@('합성 글꼴')*7; fontSize=3700; bold=$false; italic=$false; underline=$false; strikethrough=$false
                subscript=$false; superscript=$false; emboss=$false; engrave=$false; kerning=$false
                underlineColor='#000000'; strikeColor='#000000'; textColor='#000000'; shadeColor='#ffffff'; shadowColor='#000000'
                underlineType='None'; shadowType=0; outlineType=0; emphasisDot=0; underlineShape=0; strikeShape=0
                shadowOffsetX=0; shadowOffsetY=0; ratios=@(100)*7; spacings=@(0)*7; relativeSizes=@(100)*7; charOffsets=@(0)*7
            }
            para=@{
                alignment='justify'; lineSpacingType='Percent'; lineSpacing=160; marginLeft=0; marginRight=0; indent=0
                spacingBefore=0; spacingAfter=0; widowOrphan=$false; keepWithNext=$false; keepLines=$false; pageBreakBefore=$false
                fontLineHeight=$false; singleLine=$false; autoSpaceKrEn=$false; autoSpaceKrNum=$false; verticalAlign=0
                englishBreakUnit=0; koreanBreakUnit=0
            }
        })}})
        shortcuts=@(@{slot=2; styleName=[string]$style.name})
    } | ConvertTo-Json -Depth 14 | Set-Content -LiteralPath $gallery -Encoding utf8NoBOM
    $protected += Get-FileHash -LiteralPath $gallery
    $verified = & $cli preview-style-gallery $gallery $workspaces 1 | ConvertFrom-Json
    if ($LASTEXITCODE -or $verified.workspace_id -ne 1 -or $verified.declared_shortcuts[0].slot -ne 2) {
        throw 'Installed workspace CLI could not verify the synthetic profile.'
    }
    $view = Join-Path $profile 'Jueony/ViewPreferences'
    Use-Document $document {
        param($editor,$window)
        Select-BodyText $editor $window '총사업비'
        [JueonyPortableQa.Menu]::Command($window,1701)
        Select-File $editor $window '기관 스타일 프로필 선택' ''
        [JueonyPortableQa.Menu]::Command($window,1701)
        Select-File $editor $window '기관 스타일 프로필 선택' $gallery
        $review = Wait-EditorWindow $editor '기관 스타일 프로필 미리보기'
        $shown = [JueonyPortableQa.Menu]::DialogText($review,610)
        if ([JueonyPortableQa.Menu]::Owner($review) -ne $window -or ![PreviewControls]::ReadOnlyTextWithoutApply($review,610) -or
            $shown -notlike "*현재 문단 스타일 [$($style.id)] $($style.name)*".Replace('[','`[').Replace(']','`]') -or
            !$shown.Contains('같은 이름 · 다른 정의') -or !$shown.Contains('글자 크기 37pt') -or
            !$shown.Contains($verified.source_sha256) -or !$shown.Contains($verified.entries[0].styles[0].definition_sha256)) {
            throw "Read-only gallery did not show the stored paragraph and profile comparison: $shown"
        }
        End-Dialog $review 2
        'PASS N013 canceled picker, CLI digest matched, GUI read-only stored style comparison showed the same-name size difference.'
    }
    if ((Test-Path -LiteralPath $view) -and (Get-ChildItem -LiteralPath $view -Filter '*.style-shortcuts.json')) {
        throw 'Read-only profile created a shortcut assignment.'
    }
}
if ($Probe -eq 'Pdf') {
    Use-Document $document {
        param($editor,$window)
        [JueonyPortableQa.Menu]::Command($window,1041)
        $preview = Wait-EditorWindow $editor '인쇄 미리보기'
        if ([JueonyPortableQa.Menu]::Owner($preview) -ne $window) { throw 'Wrong print preview owner.' }
        if ([InstalledLocalMenu]::ButtonEnabled($preview,587)) { throw 'Single-page preview unexpectedly enables N-up PDF copy.' }
        foreach ($mode in 2,4) {
            $id = @{2=585;4=586}[$mode]
            $deadline = [DateTime]::UtcNow.AddSeconds(20)
            while (![InstalledLocalMenu]::ClickButton($preview,$id)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw "Could not set ${mode}-up preview." }
                Start-Sleep -Milliseconds 100
            }
            Start-Sleep -Milliseconds 150
            while (![InstalledLocalMenu]::ButtonEnabled($preview,587)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'PDF copy did not become available.' }
                Start-Sleep -Milliseconds 100
            }
            if ($mode -eq 2) {
                if (![InstalledLocalMenu]::ClickButton($preview,587)) { throw 'Could not open PDF cancel path.' }
                Select-File $editor $preview 'PDF로 내보내기' ''
                if (Get-ChildItem -LiteralPath $scratch -Filter '*.pdf') { throw 'PDF cancellation wrote an output.' }
                'PASS G127 save dialog cancellation preserved output directory.'
            }
            $output = Join-Path $scratch "preview-$mode.pdf"
            if (![InstalledLocalMenu]::ClickButton($preview,587)) { throw 'Could not open PDF copy path.' }
            Select-File $editor $preview 'PDF로 내보내기' $output
            $deadline = [DateTime]::UtcNow.AddSeconds(20)
            while (!(Test-Path -LiteralPath $output) -or ![InstalledLocalMenu]::ButtonEnabled($preview,587)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Preview PDF did not publish.' }
                Start-Sleep -Milliseconds 100
            }
            $pdf = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($output))
            $boxes = [regex]::Matches($pdf,'/MediaBox\s*\[0(?:\.0)?\s+0(?:\.0)?\s+([\d.]+)\s+([\d.]+)\]')
            if (!$pdf.StartsWith('%PDF-') -or [regex]::Matches($pdf,'/Type\s+/Page\b').Count -ne 1 -or
                $boxes.Count -ne 1 -or [math]::Abs([double]$boxes[0].Groups[1].Value - 595.28) -gt 0.1 -or
                [math]::Abs([double]$boxes[0].Groups[2].Value - 841.89) -gt 0.1 -or
                [regex]::Matches($pdf,'/P[01]\s+Do\b').Count -ne 2 -or $pdf -match '/P[23]\s+Do\b') {
                throw "Unexpected ${mode}-up PDF A4 sheet or placed slot count."
            }
            if ($PdfInfo) {
                $info = (& $PdfInfo $output) -join "`n"
                if ($LASTEXITCODE -or $info -notmatch '(?m)^Pages:\s+1\s*$') { throw 'Poppler disagreed with the PDF page count.' }
            }
            "PASS G127 ${mode}-up preview PDF saved one A4 sheet with two occupied slots, SHA-256 $((Get-FileHash -LiteralPath $output).Hash)."
        }
        if ((Get-FileHash "$scratch/preview-2.pdf").Hash -eq (Get-FileHash "$scratch/preview-4.pdf").Hash) {
            throw 'Different preview arrangements yielded identical PDF bytes.'
        }
        End-Dialog $preview 2
        [JueonyPortableQa.Menu]::Invoke($window,'창 닫기')
        if (!$editor.WaitForExit(8000)) {
            $ownerPresent = [InstalledLocalMenu]::IsWindow($window)
            throw "Editor did not exit after its regular Close menu (owner present: $ownerPresent)."
        }
        if ($editor.ExitCode) { throw "Editor exited with $($editor.ExitCode) after its regular Close menu." }
    }
}
foreach ($file in $protected) {
    if ((Get-FileHash -LiteralPath $file.Path).Hash -ne $file.Hash) { throw 'Protected source or profile changed.' }
}
'PASS protected synthesized inputs and profile bytes preserved.'
