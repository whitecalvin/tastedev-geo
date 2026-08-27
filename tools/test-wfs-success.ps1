param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'differential-runner-common.ps1')

function New-WfsSuccessCases {
    return @(
        [pscustomobject]@{ Id='describe-20'; Kind='xml'; Group='describe'; Query=@{
            SERVICE='WFS'; REQUEST='DescribeFeatureType'; VERSION='2.0.0'; TYPENAMES='sf:roads' } },
        [pscustomobject]@{ Id='describe-11'; Kind='xml'; Group='describe'; Query=@{
            SERVICE='WFS'; REQUEST='DescribeFeatureType'; VERSION='1.1.0'; TYPENAME='sf:roads' } },
        [pscustomobject]@{ Id='describe-10'; Kind='xml'; Group='describe'; Query=@{
            SERVICE='WFS'; REQUEST='DescribeFeatureType'; VERSION='1.0.0'; TYPENAME='sf:roads' } },
        [pscustomobject]@{ Id='geojson-20'; Kind='geojson'; Group='geojson'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads';
            COUNT='3'; OUTPUTFORMAT='application/json' } },
        [pscustomobject]@{ Id='gml-20'; Kind='xml'; Group='gml20'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads';
            COUNT='1'; STARTINDEX='0' } },
        [pscustomobject]@{ Id='filtered-projected-20'; Kind='xml'; Group='filtered-projected'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads';
            CQL_FILTER='cat=2'; PROPERTYNAME='the_geom,label'; COUNT='2' } },
        [pscustomobject]@{ Id='projected-20'; Kind='xml'; Group='gml20'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads';
            PROPERTYNAME='the_geom,label'; COUNT='1'; STARTINDEX='0' } },
        [pscustomobject]@{ Id='filtered-20'; Kind='xml'; Group='gml20'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads';
            CQL_FILTER='cat=2'; COUNT='2' } },
        [pscustomobject]@{ Id='gml-11'; Kind='xml'; Group='gml11'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='1.1.0'; TYPENAME='sf:roads';
            MAXFEATURES='1' } },
        [pscustomobject]@{ Id='gml-10'; Kind='xml'; Group='gml10'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='1.0.0'; TYPENAME='sf:roads';
            MAXFEATURES='1' } },
        [pscustomobject]@{ Id='hits-20'; Kind='xml'; Group='hits'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads';
            RESULTTYPE='hits' } },
        [pscustomobject]@{ Id='hits-11'; Kind='xml'; Group='hits'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='1.1.0'; TYPENAME='sf:roads';
            RESULTTYPE='hits' } },
        [pscustomobject]@{ Id='hits-10'; Kind='xml'; Group='hits'; Query=@{
            SERVICE='WFS'; REQUEST='GetFeature'; VERSION='1.0.0'; TYPENAME='sf:roads';
            RESULTTYPE='hits' } }
    )
}

function Test-WfsSuccessDecision([object[]]$Results) {
    return $Results.Count -eq 13 -and
        @($Results | Where-Object {
                -not $_.StatusExact -or -not $_.MediaExact -or -not $_.BodyExact
            }).Count -eq 0
}

function Invoke-SelfTest {
    $cases = @(New-WfsSuccessCases)
    $passing = @($cases | ForEach-Object {
            [pscustomobject]@{ StatusExact=$true; MediaExact=$true; BodyExact=$true }
        })
    $failing = @($passing | ForEach-Object { $_.PSObject.Copy() })
    $failing[4].BodyExact = $false
    if ($cases.Count -ne 13 -or @($cases.Id | Sort-Object -Unique).Count -ne 13 -or
        @($cases | Where-Object Group -eq 'describe').Count -ne 3 -or
        @($cases | Where-Object Group -eq 'hits').Count -ne 3 -or
        -not (Test-WfsSuccessDecision $passing) -or
        (Test-WfsSuccessDecision $failing)) {
        throw 'WFS success differential self-test failed'
    }
    Write-Output 'WFS_SUCCESS_DIFFERENTIAL_SELF_TEST=PASS'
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
    $cases = @(New-WfsSuccessCases)
    for ($index = 0; $index -lt $cases.Count; $index++) {
        $case = $cases[$index]
        $path = 'wfs?' + (ConvertTo-DifferentialQuery $case.Query)
        $reference = Invoke-DifferentialRequest $client $referenceUri $path `
            ([string]$settings.REFERENCE_READER_AUTHORIZATION)
        $candidateResponse = Invoke-DifferentialRequest $client $candidate.Uri $path `
            ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)")
        $statusExact = $reference.Status -eq 200 -and $candidateResponse.Status -eq 200
        $mediaExact = $reference.MediaType -ceq $candidateResponse.MediaType
        $bodyExact = Invoke-DifferentialSemanticComparison $case.Kind $reference.Body `
            $candidateResponse.Body $candidate.Temporary
        $result = [pscustomobject]@{
            Id = $case.Id; Group = $case.Group; StatusExact = $statusExact
            MediaExact = $mediaExact; BodyExact = $bodyExact
        }
        $results.Add($result)
        Write-Output (("WFS_SUCCESS_RESULT INDEX={0:000} ID={1} STATUS_EXACT={2} " +
            "MEDIA_EXACT={3} BODY_EXACT={4}") -f ($index + 1), $case.Id,
            $statusExact.ToString().ToLowerInvariant(),
            $mediaExact.ToString().ToLowerInvariant(),
            $bodyExact.ToString().ToLowerInvariant())
    }
    Write-Output 'CAPTURE_COUNT=13'
    if (-not (Test-WfsSuccessDecision @($results))) {
        Write-Output 'WFS_SUCCESS_DIFFERENTIAL_GATE=FAIL'
        exit 5
    }
    Write-Output 'WFS_GEOJSON_SEMANTIC_DIFFERENTIAL=PASS'
    Write-Output 'WFS_GML_SEMANTIC_DIFFERENTIAL=PASS'
    Write-Output 'WFS_FILTERED_PROJECTED_GML_DIFFERENTIAL=PASS'
    Write-Output 'WFS11_GML_SEMANTIC_DIFFERENTIAL=PASS'
    Write-Output 'WFS10_GML_SEMANTIC_DIFFERENTIAL=PASS'
    Write-Output 'WFS_VERSIONED_HITS_SEMANTIC_DIFFERENTIAL=PASS'
    Write-Output 'WFS_VERSIONED_DESCRIBE_SCHEMA_PARITY=PASS'
    Write-Output 'WFS_SUCCESS_DIFFERENTIAL_GATE=PASS'
} finally {
    if ($client) { $client.Dispose() }
    Stop-DifferentialCandidate $candidate
}
