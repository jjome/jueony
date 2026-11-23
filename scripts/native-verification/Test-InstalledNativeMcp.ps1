#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory,[Parameter(Mandatory)][string]$PdfFixture)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$kit = Join-Path $run 'kit'
$receipt = Get-Content "$run/kit-result.json" -Raw | ConvertFrom-Json
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$documentRoot = (New-Item "$scratch/documents" -ItemType Directory).FullName
$install = & "$kit/Install-NativeEditorPortable.ps1" -PackageDirectory "$kit/package" -ExpectedManifestSha256 $receipt.ManifestSha256 -InstallRoot $scratch
$start = [Diagnostics.ProcessStartInfo]::new($install.CommandLineExecutable)
$start.WorkingDirectory = $scratch
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$encoding = [Text.UTF8Encoding]::new($false)
$start.StandardInputEncoding = $encoding
$start.StandardOutputEncoding = $encoding
$start.Environment['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot"
$start.Environment['TEMP'] = $scratch
$start.Environment['TMP'] = $scratch
$null = $start.Environment.Remove('JUEONY_PDFTOTEXT')
$start.ArgumentList.Add('mcp')
$start.ArgumentList.Add($documentRoot)
$child = [Diagnostics.Process]::Start($start)
try {
    $stdout = $child.StandardOutput.ReadToEndAsync()
    $stderr = $child.StandardError.ReadToEndAsync()
    foreach ($message in @(
        '{"jsonrpc":"2.0","id":1,"method":"tools/list"}',
        '{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"offline-kit-qa","version":"1"}}}',
        '{"jsonrpc":"2.0","method":"notifications/initialized"}',
        '{"jsonrpc":"2.0","id":3,"method":"tools/list"}'
    )) { $child.StandardInput.WriteLine($message) }
    $child.StandardInput.Close()
    if (!$child.WaitForExit(15000)) { throw 'Installed MCP process timed out.' }
    $errors = $stderr.GetAwaiter().GetResult()
    if ($child.ExitCode -ne 0 -or $errors) { throw "Installed MCP exited abnormally ($($child.ExitCode)): $errors" }
    $messages = @($stdout.GetAwaiter().GetResult().Split([char]10,[StringSplitOptions]::RemoveEmptyEntries) |
        ForEach-Object { ConvertFrom-Json -AsHashtable $_ })
    if ($messages.Count -ne 3 -or $messages[0].id -ne 1 -or !$messages[0].Contains('error') -or
        $messages[1].id -ne 2 -or $messages[1].result.protocolVersion -cne '2025-11-25' -or
        $messages[1].result.serverInfo.name -cne 'jueony-doc' -or $messages[2].id -ne 3) {
        throw 'Installed MCP handshake did not match the stdio contract.'
    }
    $tools = $messages[2].result.tools
    if ($tools.Count -ne 1 -or $tools[0].name -cne 'jueony_save_edited_copy' -or
        $tools[0].inputSchema.additionalProperties -ne $false -or
        $tools[0].inputSchema.required -cnotcontains 'sourceSha256') {
        throw 'Installed MCP did not advertise the expected approved-copy tool.'
    }
    $messages | ConvertTo-Json -Depth 15 | Set-Content "$scratch/mcp-stdio.json" -Encoding utf8NoBOM
} finally {
    if (!$child.HasExited) { $child.Kill($true); $null = $child.WaitForExit(5000) }
    $child.Dispose()
}
if (@(Get-ChildItem -LiteralPath $documentRoot -Force).Count) { throw 'MCP list-only probe wrote into the document root.' }
$poppler = & "$kit/Test-NativeEditorPoppler.ps1" -Directory "$kit/poppler" -ExpectedManifestSha256 $receipt.PopplerManifestSha256 -PdfFixture $PdfFixture
if ($poppler.Status -cne 'ExtractionPassed') { throw 'Bundled Poppler extraction was not verified.' }
$null = & "$kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
[pscustomobject]@{
    Status = 'PASS'
    ProtocolVersion = $messages[1].result.protocolVersion
    Tool = $tools[0].name
    DocumentRootEmpty = $true
    Poppler = $poppler.Status
    PopplerManifestSha256 = $poppler.ManifestSha256
    PackageManifestSha256 = $receipt.ManifestSha256
}
