param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'differential-runner-common.ps1')

function New-WfsBoundaryCases {
    return @(
        [pscustomobject]@{ Id='unknown-describe'; Query=@{ SERVICE='WFS';
            REQUEST='DescribeFeatureType'; VERSION='2.0.0'; TYPENAMES='missing:unknown' } },
        [pscustomobject]@{ Id='unknown-getfeature'; Query=@{ SERVICE='WFS';
            REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='missing:unknown' } },
        [pscustomobject]@{ Id='zero-count'; Query=@{ SERVICE='WFS'; REQUEST='GetFeature';
            VERSION='2.0.0'; TYPENAMES='missing:unknown'; COUNT='0' } },
        [pscustomobject]@{ Id='negative-startindex'; Query=@{ SERVICE='WFS'; REQUEST='GetFeature';
            VERSION='2.0.0'; TYPENAMES='missing:unknown'; STARTINDEX='-1' } },
        [pscustomobject]@{ Id='unsupported-outputformat'; Query=@{ SERVICE='WFS';
            REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='missing:unknown';
            OUTPUTFORMAT='application/not-supported' } },
        [pscustomobject]@{ Id='malformed-cql-unicode'; RawQuery=
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=missing%3Aunknown&" +
            "CQL_FILTER=name%20LIKE%20%27%ED%95%9C%EA%B8%80" }
    )
}

function Test-WfsBoundaryDecision([object[]]$Results) {
    return $Results.Count -eq 6 -and @($Results | Where-Object {
                -not $_.StatusExact -or -not $_.MediaExact -or -not $_.BodyExact
            }).Count -eq 0
}

function Invoke-SelfTest {
    $cases = @(New-WfsBoundaryCases)
    $pass = @($cases | ForEach-Object {
            [pscustomobject]@{ StatusExact=$true; MediaExact=$true; BodyExact=$true }
        })
    $fail = @($pass | ForEach-Object { $_.PSObject.Copy() })
    $fail[5].StatusExact = $false
    if ($cases.Count -ne 6 -or @($cases.Id | Sort-Object -Unique).Count -ne 6 -or
        -not (Test-WfsBoundaryDecision $pass) -or (Test-WfsBoundaryDecision $fail)) {
        throw 'WFS boundary differential self-test failed'
    }
    Write-Output 'WFS_BOUNDARY_DIFFERENTIAL_SELF_TEST=PASS'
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
$client = $null
try {
    $candidate = Start-DifferentialCandidate $candidateBinary $settings $StartupTimeoutSeconds
    $client = New-DifferentialHttpClient 30
    $results = [Collections.Generic.List[object]]::new()
    $cases = @(New-WfsBoundaryCases)
    for ($index = 0; $index -lt $cases.Count; $index++) {
        $case = $cases[$index]
        $query = if ($case.RawQuery) { [string]$case.RawQuery } else {
            ConvertTo-DifferentialQuery $case.Query
        }
        $path = 'wfs?' + $query
        $reference = Invoke-DifferentialRequest $client $referenceUri $path `
            ([string]$settings.REFERENCE_READER_AUTHORIZATION)
        $candidateResponse = Invoke-DifferentialRequest $client $candidate.Uri $path `
            ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)")
        $statusExact = $reference.Status -eq $candidateResponse.Status
        $mediaExact = $reference.MediaType -ceq $candidateResponse.MediaType
        $bodyExact = Invoke-DifferentialSemanticComparison 'ogc-exception' $reference.Body `
            $candidateResponse.Body $candidate.Temporary
        $result = [pscustomobject]@{
            StatusExact=$statusExact; MediaExact=$mediaExact; BodyExact=$bodyExact
        }
        $results.Add($result)
        Write-Output (("WFS_BOUNDARY_RESULT INDEX={0:000} ID={1} STATUS_EXACT={2} " +
            "MEDIA_EXACT={3} BODY_EXACT={4}") -f ($index + 1), $case.Id,
            $statusExact.ToString().ToLowerInvariant(),
            $mediaExact.ToString().ToLowerInvariant(),
            $bodyExact.ToString().ToLowerInvariant())
    }
    Write-Output 'WFS_BOUNDARY_REQUEST_COUNT=6'
    Write-Output 'CAPTURE_COUNT=6'
    if (-not (Test-WfsBoundaryDecision @($results))) {
        Write-Output 'WFS_BOUNDARY_DIFFERENTIAL_GATE=FAIL'
        exit 5
    }
    Write-Output 'WFS_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS'
    Write-Output 'WFS_BOUNDARY_DIFFERENTIAL_GATE=PASS'
} finally {
    if ($client) { $client.Dispose() }
    Stop-DifferentialCandidate $candidate
}
