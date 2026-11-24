#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$RuntimeDirectory,
    [string]$FixtureDirectory = "$PSScriptRoot/../apps/editor-native/tests/fixtures",
    [switch]$Delete
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$Cli = (Resolve-Path -LiteralPath $Cli).ProviderPath
$RuntimeDirectory = (Resolve-Path -LiteralPath $RuntimeDirectory).ProviderPath
$FixtureDirectory = (Resolve-Path -LiteralPath $FixtureDirectory).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$out = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$root = (New-Item -ItemType Directory -Path "$out/documents").FullName
$profile = (New-Item -ItemType Directory -Path "$out/profile").FullName
$outside = (New-Item -ItemType Directory -Path "$out/other-work").FullName
$binary = (Get-FileHash -LiteralPath $Cli).Hash
$expected = "검토 🧭 e$([char]0x301)"
$replacement = if ($Delete) { '' } else { '승인된 본문 🧭' }
$unchanged = '선택 밖 본문'
$utf8 = [Text.UTF8Encoding]::new($false)
$results = [Collections.Generic.List[object]]::new()

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class G130Review {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")]
    public static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr window, uint message, IntPtr wp, IntPtr lp);
}
"@

function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path).Hash.ToLowerInvariant() }

function Start-Child([string[]]$Arguments, [switch]$Stdio) {
    $start = [Diagnostics.ProcessStartInfo]::new($Cli)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $root
    $start.RedirectStandardInput = $Stdio
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    if ($Stdio) { $start.StandardInputEncoding = $utf8 }
    $start.StandardOutputEncoding = $utf8
    $start.StandardErrorEncoding = $utf8
    $start.Environment.Clear()
    foreach ($name in 'SystemRoot', 'WINDIR', 'SystemDrive') {
        $start.Environment[$name] = [Environment]::GetEnvironmentVariable($name)
    }
    $start.Environment['PATH'] = "$RuntimeDirectory;$env:SystemRoot\System32"
    foreach ($name in 'USERPROFILE', 'APPDATA', 'LOCALAPPDATA', 'TEMP', 'TMP') {
        $start.Environment[$name] = $profile
    }
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    [Diagnostics.Process]::Start($start)
}

function Stop-Child($Child) {
    if (!$Child.HasExited) { $Child.Kill($true); $Child.WaitForExit() }
    $Child.Dispose()
}

function Invoke-Cli([string]$Id, [string[]]$Arguments, [int]$Code = 0, [string]$ErrorPattern = '') {
    $child = Start-Child $Arguments
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        if (!$child.WaitForExit(20000)) { throw "$Id timed out." }
        $output = $stdout.GetAwaiter().GetResult()
        $diagnostic = $stderr.GetAwaiter().GetResult()
        $results.Add(@{ id = $Id; exitCode = $child.ExitCode; error = $diagnostic.Trim() })
        if ($child.ExitCode -ne $Code -or ($ErrorPattern -and $diagnostic -notmatch $ErrorPattern)) {
            throw "$Id exit $($child.ExitCode): $diagnostic"
        }
        if ($Code -eq 0) { $output | ConvertFrom-Json -AsHashtable }
    } finally { Stop-Child $child }
}

function Send($Child, $Message) {
    $Child.StandardInput.WriteLine(($Message | ConvertTo-Json -Depth 8 -Compress))
    $Child.StandardInput.Flush()
}

function Read-Reply($Pending) {
    if (!$Pending.Wait(20000) -or !$Pending.Result) { throw 'No MCP reply.' }
    $Pending.Result | ConvertFrom-Json -AsHashtable
}

function Answer-Review($Child, $Pending, [int]$Button, [scriptblock]$BeforeClick) {
    $deadline = [DateTime]::UtcNow.AddSeconds(12)
    while ([DateTime]::UtcNow -lt $deadline -and !$Pending.IsCompleted) {
        $dialog = [G130Review]::FindWindow('#32770', 'Jueony — MCP edit approval')
        [uint32]$owner = 0
        if ($dialog -ne [IntPtr]::Zero) {
            [void][G130Review]::GetWindowThreadProcessId($dialog, [ref]$owner)
        }
        if ($owner -eq $Child.Id) {
            $control = [G130Review]::GetDlgItem($dialog, $Button)
            if ($control -eq [IntPtr]::Zero) { throw 'Owned approval dialog lacks the expected button.' }
            & $BeforeClick
            if (![G130Review]::PostMessage($control, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero)) {
                throw 'Could not answer the owned approval dialog.'
            }
            return
        }
        Start-Sleep -Milliseconds 50
    }
    throw 'The synthetic process did not display an accessible approval dialog.'
}

function Check-Body([string]$Path, [string]$First, [string]$Id) {
    $reopened = Invoke-Cli "$Id-inspect" @('inspect', $Path, '1')
    if ($reopened.format -cne [IO.Path]::GetExtension($Path).TrimStart('.') -or $reopened.page_count -ne 1) {
        throw "$Id did not reopen as a one-page document in its declared format."
    }
    if ($Path.EndsWith('.hwp')) {
        $check = "$out/$Id-reopened.hwpx"
        $null = Invoke-Cli "$Id-reopen" @('convert', $Path, $check)
    } else { $check = $Path }
    $zip = [IO.Compression.ZipFile]::OpenRead($check)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
        try { [xml]$doc = $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
    $body = @($doc.DocumentElement.SelectNodes("./*[local-name()='p']") | ForEach-Object {
        ($_.SelectNodes("./*[local-name()='run']/*[local-name()='t']") | ForEach-Object InnerText) -join ''
    })
    if ($body.Count -ne 2 -or
        ![string]::Equals($body[0], $First, [StringComparison]::Ordinal) -or
        ![string]::Equals($body[1], $unchanged, [StringComparison]::Ordinal)) {
        throw "$Id paragraph selection mismatch."
    }
}

function Invoke-Mcp($Child, [string]$Id, $Arguments, [int]$Button = 0, [scriptblock]$BeforeClick = {}) {
    Send $Child @{jsonrpc='2.0'; id=$Id; method='tools/call'; params=@{
        name='jueony_save_edited_copy'; arguments=$Arguments
    }}
    $pending = $Child.StandardOutput.ReadLineAsync()
    if ($Button) { Answer-Review $Child $pending $Button $BeforeClick }
    $reply = Read-Reply $pending
    if ($reply.id -ne $Id -or !$reply.Contains('result')) { throw "$Id invalid MCP reply." }
    $results.Add(@{id=$Id; button=$Button; reply=$reply.result})
    $reply.result
}

# Keep the fixture's page setup and create two plain, independently checked body paragraphs.
$fixtureSource = "$root/source.hwpx"
[IO.File]::Copy("$FixtureDirectory/win32-body-footnote.hwpx", $fixtureSource)
$zip = [IO.Compression.ZipFile]::Open($fixtureSource, 'Update')
try {
    $part = $zip.GetEntry('Contents/section0.xml')
    $reader = [IO.StreamReader]::new($part.Open())
    try { [xml]$section = $reader.ReadToEnd() } finally { $reader.Dispose() }
    $part.Delete()
    $ns = [Xml.XmlNamespaceManager]::new($section.NameTable)
    $ns.AddNamespace('hp', 'http://www.hancom.co.kr/hwpml/2011/paragraph')
    $first = $section.DocumentElement.SelectSingleNode('hp:p', $ns)
    $bodyRun = $first.SelectSingleNode('hp:run[hp:t]', $ns)
    foreach ($node in @($bodyRun.SelectNodes('*', $ns))) { [void]$bodyRun.RemoveChild($node) }
    $text = $section.CreateElement('hp', 't', $ns.LookupNamespace('hp'))
    $text.InnerText = $expected
    [void]$bodyRun.AppendChild($text)
    $second = $first.CloneNode($false)
    $second.SetAttribute('id', '3')
    $secondRun = $bodyRun.CloneNode($true)
    $secondRun.SelectSingleNode('hp:t', $ns).InnerText = $unchanged
    [void]$second.AppendChild($secondRun)
    [void]$section.DocumentElement.AppendChild($second)
    $writer = [IO.StreamWriter]::new($zip.CreateEntry('Contents/section0.xml').Open(), $utf8)
    try { $section.Save($writer) } finally { $writer.Dispose() }
} finally { $zip.Dispose() }
$null = Invoke-Cli 'fixture-hwp' @('convert', "$root/source.hwpx", "$root/source.hwp")
[IO.File]::Copy("$root/source.hwp", "$outside/separate.hwp")
$outsideHash = Digest "$outside/separate.hwp"
$credentialDirectory = (New-Item -ItemType Directory -Path "$profile/Jueony/ModelCredentials").FullName
$keyDigests = @{}
foreach ($slot in 'openai-responses', 'anthropic-messages', 'gemini-generate-content', 'hyperclova-chat-completions') {
    $keyFile = "$credentialDirectory/$slot.dpapi"
    [IO.File]::WriteAllText($keyFile, 'synthetic-unused-key-marker')
    $keyDigests[$keyFile] = Digest $keyFile
}

$credentialLocks = [Collections.Generic.List[IO.FileStream]]::new()
try {
    foreach ($keyFile in $keyDigests.Keys) {
        $credentialLocks.Add([IO.File]::Open($keyFile, 'Open', 'Read', 'None'))
    }
    foreach ($format in 'hwp', 'hwpx') {
        $other = if ($format -eq 'hwp') { 'hwpx' } else { 'hwp' }
        $source = "$root/source.$format"
        $hash = Digest $source
        $protected = "$root/protected.$format"
        $protectedTarget = "$root/protected-copy-$format.$other"
        [IO.File]::Copy("$FixtureDirectory/win32-body-footnote.$format", $protected)
        $protectedHash = Digest $protected
        $protectedText = '가😀나다'
        Check-Body $source $expected "$format-original"
        $occupied = "$root/existing-$format.$other"
        [IO.File]::WriteAllText($occupied, 'existing synthetic output')
        $occupiedHash = Digest $occupied
        $changedSource = "$root/changed.$format"
        $null = Invoke-Cli "$format-fixture-changed" @('replace-copy', '--approve', $source, $changedSource, $hash, '0', '0', $expected, '다시 저장한 원본')
        $changedHash = Digest $changedSource
        $copy = "$root/cli-$format.$other"
        $argsForCopy = @('replace-copy', '--approve', $source, $copy, $hash, '0', '0', $expected, $replacement)
        $null = Invoke-Cli "$format-cli-unapproved" @($argsForCopy[0]; $argsForCopy[2..8]) 2 'argument count'
        $changedArgs = $argsForCopy.Clone()
        $changedArgs[2] = $changedSource
        $null = Invoke-Cli "$format-cli-stale" $changedArgs 1 'approved hash or paragraph'
        $changedArgs = $argsForCopy.Clone()
        $changedArgs[7] = '검토 🧭 é'
        $null = Invoke-Cli "$format-cli-normalized" $changedArgs 1 'approved hash or paragraph'
        $null = Invoke-Cli "$format-cli-protected" @('replace-copy', '--approve', $protected, $protectedTarget,
            $protectedHash, '0', '0', $protectedText, $replacement) 1 'Unsupported'
        if ($Delete) {
            $invalid = $argsForCopy.Clone()
            $invalid[6] = '999999'
            $null = Invoke-Cli "$format-cli-out-of-range" $invalid 1 'Cannot apply'
            $invalid = $argsForCopy.Clone()
            $invalid[7] = '가' * 161
            $null = Invoke-Cli "$format-cli-overlong-expected" $invalid 1 'approved hash or paragraph'
            $invalid[7] = "`n"
            $null = Invoke-Cli "$format-cli-special-expected" $invalid 1 'approved hash or paragraph'
            $invalid[7] = ''
            $null = Invoke-Cli "$format-cli-empty-against-nonempty" $invalid 1 'approved hash or paragraph'
        }
        foreach ($item in @(@('same', $source), @('existing', $occupied))) {
            $changedArgs = $argsForCopy.Clone()
            $changedArgs[3] = $item[1]
            $null = Invoke-Cli "$format-cli-$($item[0])" $changedArgs 1 'TargetExists'
        }
        if (Test-Path -LiteralPath $copy) { throw 'Rejected CLI request created a copy.' }
        $cliReply = Invoke-Cli "$format-cli-approved" $argsForCopy
        if ($cliReply.source_format -cne $format -or $cliReply.format -cne $other -or
            $cliReply.section -ne 0 -or $cliReply.paragraph -ne 0) { throw 'CLI report did not identify the selected edit.' }
        Check-Body $copy $replacement "$format-cli-copy"
        $cliCopyHash = Digest $copy
        if ($Delete) {
            $noop = "$root/cli-noop-$format.$format"
            $null = Invoke-Cli "$format-cli-empty-noop" @('replace-copy', '--approve', $copy, $noop,
                $cliCopyHash, '0', '0', '', '')
            Check-Body $noop '' "$format-cli-noop"
        }

        $child = Start-Child @('mcp', $root) -Stdio
        try {
            $stderr = $child.StandardError.ReadToEndAsync()
            Send $child @{jsonrpc='2.0'; id=1; method='initialize'; params=@{protocolVersion='2025-11-25'}}
            if ((Read-Reply ($child.StandardOutput.ReadLineAsync())).result.protocolVersion -ne '2025-11-25') {
                throw 'MCP initialization mismatch.'
            }
            Send $child @{jsonrpc='2.0'; method='notifications/initialized'}
            Send $child @{jsonrpc='2.0'; id=2; method='tools/list'}
            if ((Read-Reply ($child.StandardOutput.ReadLineAsync())).result.tools[0].name -ne 'jueony_save_edited_copy') {
                throw 'MCP tool mismatch.'
            }
            $base = @{source="source.$format";target="mcp-$format.$other";sourceSha256=$hash;
                section=0;paragraph=0;expected=$expected;replacement=$replacement}
            $negative = @{
                same=@{target="source.$format"}; existing=@{target="existing-$format.$other"}
                stale=@{source="changed.$format"}; outside=@{source='../other-work/separate.hwp';sourceSha256=$outsideHash}
                forged=@{approved=$true}; normalized=@{expected='검토 🧭 é'}
            }
            if ($Delete) {
                $negative['out-of-range'] = @{paragraph=999999}
                $negative['overlong-expected'] = @{expected=('가' * 161)}
                $negative['special-expected'] = @{expected="`n"}
                $negative['empty-against-nonempty'] = @{expected=''}
                $missing = $base.Clone()
                $missing.Remove('replacement')
                $missingReply = Invoke-Mcp $child "$format-mcp-missing-replacement" $missing
                if ($missingReply.isError -ne $true -or $missingReply.content[0].text -ne 'Invalid edit proposal.') {
                    throw 'MCP accepted an omitted replacement field.'
                }
            }
            foreach ($name in ($negative.Keys | Sort-Object)) {
                $request = $base.Clone()
                foreach ($key in $negative[$name].Keys) { $request[$key] = $negative[$name][$key] }
                if ((Invoke-Mcp $child "$format-mcp-$name" $request).isError -ne $true) {
                    throw "$format-$name accepted."
                }
            }
            $protectedRequest = $base.Clone()
            $protectedRequest.source = "protected.$format"
            $protectedRequest.target = "protected-copy-$format.$other"
            $protectedRequest.sourceSha256 = $protectedHash
            $protectedRequest.expected = $protectedText
            $protectedReply = Invoke-Mcp $child "$format-mcp-protected" $protectedRequest 6
            if ($protectedReply.isError -ne $true -or $protectedReply.content[0].text -notmatch 'Unsupported' -or
                (Test-Path -LiteralPath $protectedTarget)) { throw 'Protected range was not rejected as an edit.' }
            $cancelled = Invoke-Mcp $child "$format-mcp-cancel" $base 7
            if ($cancelled.isError -ne $true -or $cancelled.content[0].text -ne 'Local approval was cancelled.' -or
                (Test-Path -LiteralPath "$root/$($base.target)")) { throw 'Cancel created output.' }
            $race = $base.Clone()
            $race.target = "claimed-$format.$other"
            $racePath = "$root/$($race.target)"
            $raceReply = Invoke-Mcp $child "$format-mcp-claimed" $race 6 {
                $renameDenied = $false
                try { [IO.File]::Move($source, "$root/renamed.$format") }
                catch [IO.IOException] { $renameDenied = $true }
                if (!$renameDenied) { throw 'Reviewed source could be renamed while its dialog was open.' }
                [IO.File]::WriteAllText($racePath, 'synthetic concurrent target')
            }
            if ($raceReply.isError -ne $true -or [IO.File]::ReadAllText($racePath) -cne 'synthetic concurrent target') {
                throw 'Concurrent output was overwritten.'
            }
            $saved = Invoke-Mcp $child "$format-mcp-approved" $base 6
            $report = $saved.content[0].text | ConvertFrom-Json -AsHashtable
            $mcpCopy = "$root/$($base.target)"
            if ($saved.Contains('isError') -or $report.outputSha256 -cne (Digest $mcpCopy) -or
                $report.output -cne $base.target -or $report.source_format -cne $format -or
                $report.format -cne $other -or $report.section -ne 0 -or $report.paragraph -ne 0) {
                throw 'MCP output report mismatch.'
            }
            Check-Body $mcpCopy $replacement "$format-mcp-copy"
            if ($Delete) {
                $mcpCopyHash = Digest $mcpCopy
                $noopRequest = $base.Clone()
                $noopRequest.source = $base.target
                $noopRequest.sourceSha256 = $mcpCopyHash
                $noopRequest.target = "mcp-noop-$format.$format"
                $noopRequest.expected = ''
                $response = Invoke-Mcp $child "$format-mcp-empty-noop" $noopRequest 6
                if ($response.Contains('isError')) { throw 'Approved empty range failed to save a new copy.' }
                $noopPath = "$root/$($noopRequest.target)"
                $noopReport = $response.content[0].text | ConvertFrom-Json -AsHashtable
                if ($noopReport.outputSha256 -cne (Digest $noopPath) -or (Digest $mcpCopy) -cne $mcpCopyHash) {
                    throw 'MCP empty range copy or source digest mismatch.'
                }
                Check-Body $noopPath '' "$format-mcp-noop"
            }
            $child.StandardInput.Close()
            if (!$child.WaitForExit(20000) -or $child.ExitCode -ne 0) { throw 'MCP did not close cleanly.' }
            $results.Add(@{id="$format-mcp-process";exitCode=$child.ExitCode;stderr=$stderr.GetAwaiter().GetResult()})
        } finally { Stop-Child $child }

        if ((Digest $source) -cne $hash -or (Digest $occupied) -cne $occupiedHash -or
            (Digest $changedSource) -cne $changedHash -or (Digest $protected) -cne $protectedHash -or
            (Digest $copy) -cne $cliCopyHash) {
            throw 'A source or existing target changed.'
        }
        $results.Add(@{id="$format-file-hashes";source=$hash;existing=$occupiedHash;changed=$changedHash;
            protected=$protectedHash;cliCopy=(Digest $copy);mcpCopy=(Digest $mcpCopy)})
    }
} finally {
    foreach ($lock in $credentialLocks) { $lock.Dispose() }
}

foreach ($keyFile in $keyDigests.Keys) {
    if ((Digest $keyFile) -cne $keyDigests[$keyFile]) { throw 'A synthetic credential sentinel changed.' }
}
if ((Digest "$outside/separate.hwp") -cne $outsideHash -or (Digest $Cli) -cne $binary.ToLowerInvariant()) {
    throw 'An unrelated file or CLI binary changed.'
}
[ordered]@{status='PASS';deletion=[bool]$Delete;binarySha256=$binary;otherWorkSha256=$outsideHash;
    syntheticCredentialSlots=$keyDigests.Count;cases=$results} |
    ConvertTo-Json -Depth 10 | Set-Content -LiteralPath "$out/result.json" -Encoding utf8
