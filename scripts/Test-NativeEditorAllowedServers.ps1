#requires -Version 7.0
# N045: lists the destinations the managed policy allows and, only with -Probe, checks from the
# institution network that each allowed host resolves, accepts TCP 443 and completes a verified
# TLS handshake. The probe sends no HTTP request, no credential and no document data.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$KitDirectory,
    [Parameter(Mandatory)][string]$Declaration,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-Fa-f]{64}\z')][string]$ExpectedDeclarationSha256,
    [string[]]$AcknowledgedEndpointId = @(),
    [string]$OutputPath,
    [switch]$Probe,
    [ValidateRange(2, 60)][int]$TimeoutSeconds = 10
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The allowed server check requires Windows.' }

$audit = & (Join-Path $PSScriptRoot 'Test-NativeEditorOfflineEndpoints.ps1') -KitDirectory $KitDirectory `
    -Declaration $Declaration -ExpectedDeclarationSha256 $ExpectedDeclarationSha256 `
    -AcknowledgedEndpointId $AcknowledgedEndpointId
if (!$audit.Policy.present) { throw 'The kit has no managed institution policy, so no server is allowed by policy.' }
if ($OutputPath) {
    $target = [IO.Path]::GetFullPath($OutputPath, (Get-Location).ProviderPath)
    if (Test-Path -LiteralPath $target) { throw 'The report destination already exists.' }
}

function Test-TlsHost([string]$HostName) {
    $result = [ordered]@{
        host = $HostName; port = 443; status = 'NOT_RUN'; addresses = @(); protocol = $null
        certificateSubject = $null; certificateIssuer = $null; certificateSha256 = $null; certificateNotAfterUtc = $null
        error = $null
    }
    try {
        $result.addresses = @([Net.Dns]::GetHostAddresses($HostName) | ForEach-Object { $_.ToString() })
    } catch {
        $result.status = 'DNS_FAILED'; $result.error = $_.Exception.Message
        return $result
    }
    $client = [Net.Sockets.TcpClient]::new()
    try {
        $pending = $client.ConnectAsync($HostName, 443)
        if (!$pending.Wait($TimeoutSeconds * 1000) -or !$client.Connected) {
            $result.status = 'TCP_FAILED'; $result.error = 'No TCP connection within the time limit.'
            return $result
        }
        $client.ReceiveTimeout = $TimeoutSeconds * 1000
        $client.SendTimeout = $TimeoutSeconds * 1000
        # The default validation uses the Windows trust store, including an institution inspection CA.
        $tls = [Net.Security.SslStream]::new($client.GetStream(), $false)
        try {
            $tls.AuthenticateAsClient($HostName)
            $certificate = [Security.Cryptography.X509Certificates.X509Certificate2]::new($tls.RemoteCertificate)
            $result.protocol = $tls.SslProtocol.ToString()
            $result.certificateSubject = $certificate.Subject
            $result.certificateIssuer = $certificate.Issuer
            $result.certificateSha256 = [Convert]::ToHexString(
                [Security.Cryptography.SHA256]::HashData($certificate.RawData)).ToLowerInvariant()
            $result.certificateNotAfterUtc = $certificate.NotAfter.ToUniversalTime().ToString('o')
            $result.status = 'REACHABLE'
        } catch {
            $result.status = 'TLS_FAILED'; $result.error = $_.Exception.GetBaseException().Message
        } finally { $tls.Dispose() }
    } catch {
        $result.status = 'TCP_FAILED'; $result.error = $_.Exception.GetBaseException().Message
    } finally { $client.Dispose() }
    return $result
}

$allowed = @($audit.Policy.rules | ForEach-Object {
    [ordered]@{
        provider = $_.provider; model = $_.model; destination = $_.destination
        uploads = @($_.uploads); endpointId = $_.endpointId; host = ([Uri]$_.destination).Host
    }
})
$allowedHosts = @($allowed | ForEach-Object { $_.host } | Sort-Object -Unique)
$denied = @($audit.Endpoints | Where-Object { $_.state -ceq 'denied-by-policy' } | ForEach-Object { $_.id })
$probes = @(foreach ($name in $allowedHosts) {
    if ($Probe) { Test-TlsHost $name } else { [ordered]@{ host = $name; port = 443; status = 'NOT_RUN' } }
})
$unreachable = @($probes | Where-Object { $_.status -cnotin 'REACHABLE', 'NOT_RUN' })
$status = if (!$allowed.Count) { 'PolicyDeniesAll' }
    elseif (!$Probe) { 'AllowedServersListed' }
    elseif ($unreachable.Count) { 'AllowedServersUnreachable' }
    else { 'AllowedServersReachable' }

$report = [ordered]@{
    schema = 1
    kind = 'n045-allowed-servers'
    createdUtc = [DateTime]::UtcNow.ToString('o')
    status = $status
    probeRun = $Probe.IsPresent
    declarationSha256 = $audit.DeclarationSha256
    packageManifestSha256 = $audit.PackageManifestSha256
    policySha256 = $audit.Policy.sha256
    allowed = $allowed
    deniedByPolicyEndpointIds = $denied
    declaredServiceUrls = $audit.DeclaredServiceUrls
    probes = $probes
    limits = @(
        'The probe shows that the network path and certificate chain work from this PC. It does not send a model request.'
        'A destination outside the policy is refused by the product before any connection. That refusal is covered by the product test native_institution_policy_guards_model_menu_dispatch.'
    )
}
if ($OutputPath) {
    $stream = [IO.File]::Open($target, [IO.FileMode]::CreateNew)
    try {
        $bytes = [Text.UTF8Encoding]::new($false).GetBytes(($report | ConvertTo-Json -Depth 8))
        $stream.Write($bytes, 0, $bytes.Length)
    } finally { $stream.Dispose() }
}
if ($status -ceq 'AllowedServersUnreachable') {
    throw "Allowed servers are not reachable: $(@($unreachable | ForEach-Object { "$($_.host) $($_.status)" }) -join ', ')"
}
[pscustomobject]$report
