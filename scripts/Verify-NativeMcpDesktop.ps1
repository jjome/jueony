#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$IsolatedCli,
    [Parameter(Mandatory)][string]$FixtureDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$cli = (Resolve-Path -LiteralPath $IsolatedCli).ProviderPath
$fixture = (Resolve-Path -LiteralPath $FixtureDirectory).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$binary = (Get-FileHash -LiteralPath $cli).Hash
$observed = foreach ($format in 'hwp', 'hwpx') {
    $other = if ($format -eq 'hwp') { 'hwpx' } else { 'hwp' }
    $original = Join-Path $fixture "page-source.$format"
    $originalHash = (Get-FileHash -LiteralPath $original).Hash
    foreach ($choice in 'cancel','approve') {
        $name = "$format-$choice"
        $dir = (New-Item -ItemType Directory -Path (Join-Path $output $name)).FullName
        $source = Join-Path $dir "source.$format"
        $target = Join-Path $dir "copy.$other"
        [IO.File]::Copy($original, $source)
        $occupied = Join-Path $dir "occupied.$other"
        [IO.File]::WriteAllBytes($occupied, [Text.Encoding]::UTF8.GetBytes('keep existing destination'))
        $occupiedHash = (Get-FileHash -LiteralPath $occupied).Hash
        $request = @{
            source = "source.$format"; target = "copy.$other"; sourceSha256 = $originalHash.ToLowerInvariant()
            section = 0; paragraph = 0; expected = '앞쪽 Alpha다음쪽 Bravo'; replacement = '승인 사본'
        }
        $collision = $request.Clone()
        $collision.target = "occupied.$other"
        $messages = @(
            @{ jsonrpc = '2.0'; id = 1; method = 'initialize'; params = @{ protocolVersion = '2025-11-25' } }
            @{ jsonrpc = '2.0'; method = 'notifications/initialized' }
            @{ jsonrpc = '2.0'; id = 2; method = 'tools/list' }
            @{ jsonrpc = '2.0'; id = 3; method = 'tools/call'; params = @{ name = 'jueony_save_edited_copy'; arguments = $collision } }
            @{ jsonrpc = '2.0'; id = 4; method = 'tools/call'; params = @{ name = 'jueony_save_edited_copy'; arguments = $request } }
        )
        $start = [Diagnostics.ProcessStartInfo]::new($cli)
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardInput = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $start.StandardInputEncoding = [Text.UTF8Encoding]::new($false)
        $start.StandardOutputEncoding = [Text.Encoding]::UTF8
        $start.StandardErrorEncoding = [Text.Encoding]::UTF8
        $start.ArgumentList.Add('mcp')
        $start.ArgumentList.Add($dir)
        $start.Environment['JUEONY_VERIFY_MCP_DECISION'] = $choice
        $start.Environment['TEMP'] = $dir
        $start.Environment['TMP'] = $dir
        $child = [Diagnostics.Process]::Start($start)
        try {
            $stdout = $child.StandardOutput.ReadToEndAsync()
            $stderr = $child.StandardError.ReadToEndAsync()
            foreach ($message in $messages) { $child.StandardInput.WriteLine((ConvertTo-Json $message -Depth 6 -Compress)) }
            $child.StandardInput.Close()
            if (!$child.WaitForExit(20000)) {
                $child.Kill($true)
                $child.WaitForExit()
            }
            $log = $stdout.GetAwaiter().GetResult()
            $diagnostic = $stderr.GetAwaiter().GetResult()
            Set-Content -LiteralPath "$dir/stdout.jsonl" -Value $log -NoNewline -Encoding utf8
            Set-Content -LiteralPath "$dir/desktop.log" -Value $diagnostic -NoNewline -Encoding utf8
            if ($child.ExitCode -ne 0) { throw "$name exited $($child.ExitCode)." }
            $button = if ($choice -eq 'cancel') { 7 } else { 6 }
            if (!$diagnostic.Contains("Owned MCP approval dialog answered ID $button")) { throw "$name did not answer its dialog." }
            $replies = @($log -split '\r?\n' | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json -AsHashtable })
            if ($replies.Count -ne 4 -or $replies[0].result.protocolVersion -ne '2025-11-25' -or
                $replies[1].result.tools[0].name -ne 'jueony_save_edited_copy' -or
                $replies[2].result.isError -ne $true -or $replies[3].id -ne 4) {
                throw "$name MCP response contract mismatch."
            }
            $targetHash = $null
            if ($choice -eq 'cancel') {
                if ($replies[3].result.isError -ne $true -or (Test-Path -LiteralPath $target)) { throw "$name cancellation wrote a target." }
            } else {
                $result = $replies[3].result.content[0].text | ConvertFrom-Json
                $targetHash = (Get-FileHash -LiteralPath $target).Hash
                if ($result.outputSha256 -ne $targetHash) { throw "$name output digest mismatch." }
            }
            foreach ($actual in $source, $original) {
                if ((Get-FileHash -LiteralPath $actual).Hash -ne $originalHash) { throw "$name source changed." }
            }
            if ((Get-FileHash -LiteralPath $occupied).Hash -ne $occupiedHash) { throw "$name occupied target changed." }
            @{ id = $name; exitCode = $child.ExitCode; sourceSha256 = $originalHash; outputSha256 = $targetHash;
                occupiedSha256 = $occupiedHash; dialogButton = $button }
        } finally {
            $child.Dispose()
        }
    }
}
if ((Get-FileHash -LiteralPath $cli).Hash -ne $binary) { throw 'MCP executable changed.' }
[ordered]@{ status = 'AUTOMATED_PASS'; binarySha256 = $binary; cases = @($observed) } |
    ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$output/mcp-desktop.json" -Encoding utf8
