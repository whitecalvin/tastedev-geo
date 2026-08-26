param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'differential-runner-common.ps1')

function Invoke-SlowReaderDisconnect(
    [Net.Http.HttpClient]$Client,
    [Uri]$BaseUri,
    [string]$PathAndQuery,
    [string]$Authorization
) {
    $request = [Net.Http.HttpRequestMessage]::new(
        [Net.Http.HttpMethod]::Get, [Uri]::new($BaseUri, $PathAndQuery))
    $response = $null
    $stream = $null
    try {
        $request.Version = [Version]::new(1, 1)
        $request.VersionPolicy = [Net.Http.HttpVersionPolicy]::RequestVersionExact
        if (-not $request.Headers.TryAddWithoutValidation('Authorization', $Authorization)) {
            throw 'AUTHORIZATION_HEADER_INVALID'
        }
        $response = $Client.Send(
            $request, [Net.Http.HttpCompletionOption]::ResponseHeadersRead)
        $statusExpected = [int]$response.StatusCode -eq 200
        $mediaType = if ($response.Content.Headers.ContentType) {
            [string]$response.Content.Headers.ContentType.MediaType
        } else { 'none' }
        $mediaExpected = $mediaType -ceq 'application/json'
        $stream = $response.Content.ReadAsStream()
        $oneByte = [byte[]]::new(1)
        $bodyStarted = $stream.Read($oneByte, 0, 1) -eq 1
        Start-Sleep -Milliseconds 250
        return [pscustomobject]@{
            StatusExpected = $statusExpected
            MediaExpected = $mediaExpected
            BodyStarted = $bodyStarted
        }
    } catch [OperationCanceledException] { throw 'SLOW_CLIENT_STREAM_TIMEOUT' }
    catch { throw 'SLOW_CLIENT_STREAM_REQUEST_FAILED' }
    finally {
        if ($stream) { $stream.Dispose() }
        if ($response) { $response.Dispose() }
        $request.Dispose()
    }
}

function Test-SlowClientDecision(
    [object[]]$Results,
    [bool]$ReferenceRecovered,
    [bool]$CandidateRecovered
) {
    return $Results.Count -eq 4 -and $ReferenceRecovered -and $CandidateRecovered -and
        @($Results | Where-Object {
                -not $_.ReferenceStatusExpected -or -not $_.ReferenceMediaExpected -or
                -not $_.ReferenceBodyStarted -or -not $_.CandidateStatusExpected -or
                -not $_.CandidateMediaExpected -or -not $_.CandidateBodyStarted
            }).Count -eq 0
}

function Invoke-SelfTest {
    $pass = @(1..4 | ForEach-Object { [pscustomobject]@{
                ReferenceStatusExpected=$true; ReferenceMediaExpected=$true;
                ReferenceBodyStarted=$true; CandidateStatusExpected=$true;
                CandidateMediaExpected=$true; CandidateBodyStarted=$true
            } })
    $changed = @($pass | ForEach-Object { $_.PSObject.Copy() })
    $changed[3].CandidateBodyStarted = $false
    if (-not (Test-SlowClientDecision $pass $true $true) -or
        (Test-SlowClientDecision $changed $true $true) -or
        (Test-SlowClientDecision $pass $false $true) -or
        (Test-SlowClientDecision $pass $true $false)) {
        throw 'SLOW_CLIENT_HTTP_RECOVERY_SELF_TEST_FAILED'
    }
    Write-Output 'SLOW_CLIENT_HTTP_RECOVERY_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$settings = Get-DifferentialSettings $EnvFile @(
    'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'TASTEGEO_DIFF_READER_TOKEN',
    'GEOSERVER_DATA_DIR', 'POSTGIS_URL')
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) { throw 'CANDIDATE_BINARY_UNAVAILABLE' }
$candidateBinary = (Resolve-Path -LiteralPath $CandidateBinaryPath).Path
Assert-DifferentialReleaseBinding $candidateBinary ([bool]$RequireReleaseEvidence)
$referenceUri = Get-DifferentialReferenceUri ([string]$settings.REFERENCE_URL)
$candidate = $null
$referenceClient = $null
$candidateClient = $null
try {
    $candidate = Start-DifferentialCandidate $candidateBinary $settings $StartupTimeoutSeconds
    $referenceClient = New-DifferentialHttpClient 10
    $candidateClient = New-DifferentialHttpClient 10
    $streamPath = 'wfs?' + (ConvertTo-DifferentialQuery @{ SERVICE='WFS'; VERSION='2.0.0';
            REQUEST='GetFeature'; TYPENAMES='sf:roads'; OUTPUTFORMAT='application/json';
            COUNT='1000000' })
    $results = [Collections.Generic.List[object]]::new()
    for ($index = 0; $index -lt 4; $index++) {
        try {
            $reference = Invoke-SlowReaderDisconnect $referenceClient $referenceUri $streamPath `
                ([string]$settings.REFERENCE_READER_AUTHORIZATION)
        } catch { throw 'REFERENCE_SLOW_CLIENT_REQUEST_FAILED' }
        try {
            $candidateResult = Invoke-SlowReaderDisconnect $candidateClient $candidate.Uri `
                $streamPath ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)")
        } catch { throw 'CANDIDATE_SLOW_CLIENT_REQUEST_FAILED' }
        $result = [pscustomobject]@{
            ReferenceStatusExpected=$reference.StatusExpected
            ReferenceMediaExpected=$reference.MediaExpected
            ReferenceBodyStarted=$reference.BodyStarted
            CandidateStatusExpected=$candidateResult.StatusExpected
            CandidateMediaExpected=$candidateResult.MediaExpected
            CandidateBodyStarted=$candidateResult.BodyStarted
        }
        $results.Add($result)
        Write-Output (("SLOW_CLIENT_RESULT INDEX={0:000} REFERENCE_STATUS_EXPECTED={1} " +
            "REFERENCE_MEDIA_EXPECTED={2} REFERENCE_BODY_STARTED={3} " +
            "CANDIDATE_STATUS_EXPECTED={4} CANDIDATE_MEDIA_EXPECTED={5} " +
            "CANDIDATE_BODY_STARTED={6}") -f ($index + 1),
            $result.ReferenceStatusExpected.ToString().ToLowerInvariant(),
            $result.ReferenceMediaExpected.ToString().ToLowerInvariant(),
            $result.ReferenceBodyStarted.ToString().ToLowerInvariant(),
            $result.CandidateStatusExpected.ToString().ToLowerInvariant(),
            $result.CandidateMediaExpected.ToString().ToLowerInvariant(),
            $result.CandidateBodyStarted.ToString().ToLowerInvariant())
    }
    $capabilitiesPath = 'wfs?' + (ConvertTo-DifferentialQuery @{
            SERVICE='WFS'; VERSION='2.0.0'; REQUEST='GetCapabilities' })
    try {
        $referenceFollowup = Invoke-DifferentialRequest $referenceClient $referenceUri `
            $capabilitiesPath ([string]$settings.REFERENCE_READER_AUTHORIZATION)
        $referenceRecovered = $referenceFollowup.Status -eq 200
    } catch { throw 'REFERENCE_FOLLOWUP_REQUEST_FAILED' }
    try {
        $candidateFollowup = Invoke-DifferentialRequest $candidateClient $candidate.Uri `
            $capabilitiesPath ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)")
        $candidateRecovered = $candidateFollowup.Status -eq 200
    } catch { throw 'CANDIDATE_FOLLOWUP_REQUEST_FAILED' }
    Write-Output ("REFERENCE_FOLLOWUP_RECOVERED={0}" -f
        $referenceRecovered.ToString().ToLowerInvariant())
    Write-Output ("CANDIDATE_FOLLOWUP_RECOVERED={0}" -f
        $candidateRecovered.ToString().ToLowerInvariant())
    Write-Output 'CAPTURE_COUNT=4'
    if (-not (Test-SlowClientDecision @($results) $referenceRecovered $candidateRecovered)) {
        Write-Output 'SLOW_CLIENT_HTTP_RECOVERY_GATE=FAIL'
        exit 5
    }
    Write-Output 'SLOW_CLIENT_HTTP_RECOVERY_GATE=PASS'
} finally {
    if ($referenceClient) { $referenceClient.Dispose() }
    if ($candidateClient) { $candidateClient.Dispose() }
    Stop-DifferentialCandidate $candidate
}
