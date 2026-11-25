#requires -Version 7.0
param([Parameter(Mandatory)][string]$Kit, [Parameter(Mandatory)][string]$ScratchDirectory,
    [Parameter(Mandatory)][string]$Fixture)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$kitPath = (Resolve-Path -LiteralPath $Kit).Path
$manifest = '03b68f4f20aa9f48a74120a845793f02d9229d441c485ac31eefba9396d06813'
$gui = '410463a636b9eb7073fc3380d85397c68612befa29f3f686134ca9464dd2bd5f'
$cli = 'bf8c0b68d0444700f2f190f4afb4e23403401677e4b2cddb55f2073e0e5d5730'
function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path).Hash.ToLowerInvariant() }
foreach ($item in @(@('package.json',$manifest),@('jueony-editor-native.exe',$gui),@('jueony-doc.exe',$cli))) {
    $actual = Digest "$kitPath/package/$($item[0])"
    if ($actual -cne $item[1]) { throw "Unexpected kit file hash for $($item[0])." }
    Write-Output "$($item[0]) $actual"
}
foreach ($helper in @(
    @{ file="$root/scripts/test-native-editor-portable-install.ps1"; names=@('Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow') },
    @{ file="$PSScriptRoot/Test-InstalledStoriesAndPicture.ps1"; names=@('End-Dialog') }
)) {
    $ast = [scriptblock]::Create((Get-Content -LiteralPath $helper.file -Raw)).Ast
    foreach ($name in $helper.names) {
        $fn = $ast.Find({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name },$true)
        . ([scriptblock]::Create($fn.Extent.Text))
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
Initialize-TestMenu
foreach ($helper in @(@('Test-InstalledPdfReference.ps1','class PdfReferenceList'),
    @('Test-InstalledKeyboardNotes.ps1','class OwnedEditorKeys'), @('Test-InstalledStoriesAndPicture.ps1','class PictureHit'))) {
    $source = Get-Content "$PSScriptRoot/$($helper[0])" -Raw
    $type = [regex]::Matches($source,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@") |
        Where-Object { $_.Groups[1].Value.Contains($helper[1]) } | Select-Object -First 1
    Add-Type -TypeDefinition $type.Groups[1].Value
}
Add-Type -AssemblyName System.Drawing.Common
function Save-Diagnostic([IntPtr]$Window, [string]$Path) {
    $size = [OwnedEditorKeys]::Size($Window)
    $bitmap = [Drawing.Bitmap]::new($size[0],$size[1])
    try {
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        try {
            $dc = $graphics.GetHdc()
            try { if (![OwnedEditorKeys]::PrintWindow($Window,$dc,2)) { return } }
            finally { $graphics.ReleaseHdc($dc) }
        } finally { $graphics.Dispose() }
        $bitmap.Save($Path,[Drawing.Imaging.ImageFormat]::Png)
    } finally { $bitmap.Dispose() }
}
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$install = & "$kitPath/Install-NativeEditorPortable.ps1" -PackageDirectory "$kitPath/package" -ExpectedManifestSha256 $manifest -InstallRoot $scratch
if ((Digest $install.EditorExecutable) -cne $gui -or (Digest $install.CommandLineExecutable) -cne $cli) {
    throw 'Installed binaries failed hash verification.'
}
function Convert-Copy([string]$Source, [string]$Target) {
    $process = Start-TestProcess $install.CommandLineExecutable @('convert',$Source,$Target) $scratch -Capture
    try {
        if (!$process.WaitForExit(15000) -or $process.ExitCode -ne 0) { throw "Convert failed for $Source." }
    } finally { Stop-TestProcess $process; $process.Dispose() }
}
function Assert-Sections([string]$Document, [string]$Kind) {
    $null = & $install.CommandLineExecutable inspect $Document
    if ($LASTEXITCODE) { throw "Installed CLI could not reopen $Document." }
    $xmlPath = $Document
    if ([IO.Path]::GetExtension($Document) -eq '.hwp') {
        $xmlPath = "$Document.audit.hwpx"
        Convert-Copy $Document $xmlPath
    }
    $zip = [IO.Compression.ZipFile]::OpenRead($xmlPath)
    try {
        $sections = @($zip.Entries | Where-Object FullName -Match '^Contents/section\d+\.xml$')
        if ($sections.Count -ne 2) { throw 'Unexpected section count.' }
        for ($index=0; $index -lt 2; $index++) {
            $reader = [IO.StreamReader]::new($zip.GetEntry("Contents/section$index.xml").Open())
            try { [xml]$xml = $reader.ReadToEnd() } finally { $reader.Dispose() }
            $stories = $xml.SelectNodes("//*[local-name()='header' or local-name()='footer']")
            if ($index -eq 1 -and $Kind) {
                if ($stories.Count -ne 1 -or $stories[0].LocalName -cne $Kind -or $stories[0].InnerText) {
                    throw "Expected one empty $Kind in the second section."
                }
            } elseif ($stories.Count) { throw "Unexpected story in section $index." }
            $expected = if ($index -eq 0) { 'First' } else { 'Second' }
            if ($xml.DocumentElement.InnerText -cne $expected) { throw 'Body text changed.' }
        }
    } finally { $zip.Dispose() }
}
function Save-WorkingCopy([IntPtr]$Window, [string]$Path) {
    $before = Digest $Path
    [JueonyPortableQa.Menu]::Invoke($Window,'저장')
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    while ((Digest $Path) -ceq $before) {
        if ([DateTime]::UtcNow -ge $deadline) {
            Save-Diagnostic $Window "$scratch/missing-save.png"
            throw "The working copy was not saved: $Path."
        }
        Start-Sleep -Milliseconds 100
    }
}
$fixturePath = (Resolve-Path -LiteralPath $Fixture).Path
$hwpx = Join-Path $scratch 'source.hwpx'
$hwp = Join-Path $scratch 'source.hwp'
[IO.File]::Copy($fixturePath,$hwpx)
Convert-Copy $hwpx $hwp
foreach ($source in $hwpx,$hwp) {
    $ext = [IO.Path]::GetExtension($source)
    $original = Digest $source
    Write-Output "original $ext $original"
    foreach ($item in @(@('header','빈 머리말 만들기 검토…',1669,'머리말'),@('footer','빈 꼬리말 만들기 검토…',1670,'꼬리말'))) {
        $working = "$scratch/$($item[0])-working$ext"
        [IO.File]::Copy($source,$working)
        $editor = Start-TestProcess $install.EditorExecutable @($working) $scratch
        try {
            $window = Wait-EditorWindow $editor "$([IO.Path]::GetFileName($working)) — Jueony"
            if ([JueonyPortableQa.Menu]::CommandId($window,$item[1]) -ne $item[2]) { throw 'Unexpected A021 command ID.' }
            [JueonyPortableQa.Menu]::Invoke($window,'다음 쪽')
            Start-Sleep -Milliseconds 250
            [PictureHit]::Select($window,125,140)
            foreach ($answer in 2,1) {
                [JueonyPortableQa.Menu]::Command($window,$item[2])
                try { $dialog = Wait-EditorWindow $editor 'AI 본문 변경 확인' }
                catch { Save-Diagnostic $window "$scratch/missing-review.png"; throw }
                if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $window) { throw 'Wrong review owner.' }
                $before = [JueonyPortableQa.Menu]::DialogText($dialog,108)
                $after = [JueonyPortableQa.Menu]::DialogText($dialog,109)
                if ($before -cne "2구역에 $($item[3]) 없음" -or $after -cne "2구역의 전체 쪽에 빈 $($item[3]) 선언") {
                    throw "Unexpected review before '$before' after '$after'."
                }
                End-Dialog $dialog $answer
                $phase = if ($answer -eq 2) { 'cancel' } else { 'apply' }
                Write-Output "$ext/$($item[0])/$phase $before -> $after"
                $saved = "$scratch/$($item[0])-$phase$ext"
                if ($answer -eq 1) { Save-WorkingCopy $window $working }
                elseif ((Digest $working) -cne $original) { throw 'Cancel changed the working copy.' }
                [IO.File]::Copy($working,$saved)
                Assert-Sections $saved $(if ($answer -eq 1) { $item[0] } else { '' })
                Write-Output "copy $([IO.Path]::GetFileName($saved)) $(Digest $saved)"
            }
            [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
            $undone = "$scratch/$($item[0])-undo$ext"
            Save-WorkingCopy $window $working
            [IO.File]::Copy($working,$undone)
            Assert-Sections $undone ''
            Write-Output "copy $([IO.Path]::GetFileName($undone)) $(Digest $undone)"
            if ((Digest $source) -cne $original) { throw 'Original source changed.' }
            if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(10000) -or $editor.ExitCode -ne 0) { throw 'Editor did not close normally.' }
        } finally { Stop-TestProcess $editor; $editor.Dispose() }
    }
}
