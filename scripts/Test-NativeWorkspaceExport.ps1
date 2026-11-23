#requires -Version 7.0
param([Parameter(Mandatory)][string]$Executable)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'This test requires the Windows jueony-workspace executable.' }
$cli = (Get-Item -LiteralPath $Executable).FullName
$repository = Split-Path -Parent $PSScriptRoot
$trial = Join-Path $repository "build/rhwp-wrap/nr18-synthetic-export-$([guid]::NewGuid().ToString('N'))"
$sourceDirectory = Join-Path $trial 'source'
$destination = Join-Path $trial 'destination'
$separate = Join-Path $trial 'separate'
New-Item -ItemType Directory -Path $sourceDirectory, $destination, $separate | Out-Null
$source = Join-Path $sourceDirectory 'synthetic-webview-v1.json'

function Invoke-WorkspaceCli([string[]]$Arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new($cli)
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw $stderr.GetAwaiter().GetResult() }
        return $stdout.GetAwaiter().GetResult()
    } finally {
        $process.Dispose()
    }
}

# Build the old record entirely in memory. The extras exercise the export allowlist.
$omitted = 'synthetic-omitted-field'
$legacy = @{
    version = 1
    activeWorkspaceId = 'a'
    workspaces = @(
        @{ id = 'a'; name = '합성 회계'; activeChatId = 'a1'; activeDocumentId = $omitted }
        @{ id = 'b'; name = '합성 총무'; activeChatId = 'b1' }
    )
    chats = @(
        @{ id = 'a1'; workspaceId = 'a'; title = '검토'; modelId = $omitted; messages = @(
            @{ id = 'm1'; role = 'user'; text = '합성 회계 메시지 📝'; runId = $omitted }
        ) }
        @{ id = 'b1'; workspaceId = 'b'; title = '기록'; messages = @(
            @{ id = 'm2'; role = 'assistant'; text = '합성 총무 메시지' }
        ) }
    )
    folders = @(@{ id = $omitted })
    models = @(@{ id = $omitted })
}
$export = [ordered]@{
    format = 'jueony-webview-workspace-export'
    exportVersion = 1
    state = [ordered]@{
        version = $legacy.version
        activeWorkspaceId = $legacy.activeWorkspaceId
        workspaces = @($legacy.workspaces | ForEach-Object {
            [ordered]@{ id = $_.id; name = $_.name; activeChatId = $_.activeChatId }
        })
        chats = @($legacy.chats | ForEach-Object {
            [ordered]@{
                id = $_.id; workspaceId = $_.workspaceId; title = $_.title
                messages = @($_.messages | ForEach-Object {
                    [ordered]@{ id = $_.id; role = $_.role; text = $_.text }
                })
            }
        })
    }
}
$export | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $source -Encoding utf8NoBOM
$helpText = Invoke-WorkspaceCli @('--help')
foreach ($contract in @($export.format, "exportVersion $($export.exportVersion)", "state.version $($export.state.version)", 'preview-sha256')) {
    if (!$helpText.Contains($contract)) { throw "CLI help does not describe $contract." }
}
if ((Get-Content -LiteralPath $source -Raw).Contains($omitted)) { throw 'Unsupported fields reached the export.' }
$digest = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
$previewText = Invoke-WorkspaceCli @('preview', $source)
$preview = ConvertFrom-Json -InputObject $previewText
if ($preview.sha256 -cne $digest -or $preview.workspaces.Count -ne 2 -or
    $preview.workspaces[0].active_chat -cne '검토' -or !$preview.workspaces[0].active -or
    $preview.workspaces[1].active -or $previewText.Contains('합성 회계 메시지')) {
    throw 'Unexpected preview or source digest.'
}
if (Get-ChildItem -LiteralPath $destination -Force) { throw 'Preview wrote to the destination.' }
$null = Invoke-WorkspaceCli @('import', $source, $destination, $preview.sha256)
$reported = Invoke-WorkspaceCli @('inspect', $destination)
$expected = ConvertTo-Json -InputObject $preview.workspaces -Compress
if ($reported.Trim() -cne $expected) { throw 'The new process did not read the reviewed workspace summary.' }
if ((Invoke-WorkspaceCli @('inspect', $separate)).Trim() -cne '[]' -or
    (Get-ChildItem -LiteralPath $separate -Force)) { throw 'The separate profile changed.' }
if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant() -cne $digest) {
    throw 'The source export changed.'
}
$snapshot = Get-Content -LiteralPath (Join-Path $destination 'workspaces.json') -Raw | ConvertFrom-Json
$a = $snapshot.state.workspaces[0].threads[0].messages[0]
$b = $snapshot.state.workspaces[1].threads[0].messages[0]
if ($a.text -cne '합성 회계 메시지 📝' -or $a.role -cne 'user' -or
    $b.text -cne '합성 총무 메시지' -or $b.role -cne 'assistant') {
    throw 'The imported messages did not stay with their workspaces.'
}
[ordered]@{ result = 'passed'; workspaces = 2; sourceSha256 = $digest; evidenceDirectory = $trial } |
    ConvertTo-Json -Compress
