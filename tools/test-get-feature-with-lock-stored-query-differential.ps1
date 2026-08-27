param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'differential-runner-common.ps1')

function Read-StoredQueryLockDecision([byte[]]$Body, [int]$Status, [string]$MediaType) {
    if ($Body.Length -eq 0 -or $Body.Length -gt 1MB) {
        throw 'STORED_QUERY_LOCK_XML_SIZE_INVALID'
    }
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $settings.MaxCharactersInDocument = 1MB
    $stream = [IO.MemoryStream]::new($Body, $false)
    try {
        $reader = [Xml.XmlReader]::Create($stream, $settings)
        try {
            $document = [Xml.XmlDocument]::new()
            $document.XmlResolver = $null
            $document.Load($reader)
        } finally { $reader.Dispose() }
    } catch { throw 'STORED_QUERY_LOCK_XML_INVALID' }
    finally { $stream.Dispose() }

    $exception = $document.SelectSingleNode(
        '//*[local-name()="Exception" or local-name()="ServiceException"]')
    $code = if ($exception) { [string]$exception.GetAttribute('exceptionCode') } else { '' }
    if ([string]::IsNullOrWhiteSpace($code) -and $exception) {
        $code = [string]$exception.GetAttribute('code')
    }
    $locator = if ($exception) { [string]$exception.GetAttribute('locator') } else { '' }
    if ($code -notmatch '^[A-Za-z0-9_.:-]{1,128}$' -or
        $locator -notmatch '^[A-Za-z0-9_.:-]{1,128}$') {
        throw 'STORED_QUERY_LOCK_EXCEPTION_IDENTITY_INVALID'
    }
    return [pscustomobject]@{
        Status = $Status
        MediaType = $MediaType
        Root = [string]$document.DocumentElement.LocalName
        Code = $code
        Locator = $locator
        LockIdentifierPresent = -not [string]::IsNullOrWhiteSpace(
            [string]$document.DocumentElement.GetAttribute('lockId'))
    }
}

function Test-StoredQueryLockDecision([object[]]$Results) {
    return $Results.Count -eq 2 -and @($Results | Where-Object {
                -not $_.ReferenceExpected -or -not $_.CandidateExpected -or
                -not $_.MediaExact -or -not $_.BodyExact
            }).Count -eq 0
}

function Test-ExpectedStoredQueryLockDecision([pscustomobject]$Decision) {
    return $Decision.Status -eq 400 -and $Decision.Root -ceq 'ExceptionReport' -and
        $Decision.Code -ceq 'InvalidParameterValue' -and
        $Decision.Locator -ceq 'STOREDQUERY_ID' -and
        -not $Decision.LockIdentifierPresent
}

function Get-BoundedReferenceFeatureId([byte[]]$Body) {
    if ($Body.Length -eq 0 -or $Body.Length -gt 1MB) {
        throw 'REFERENCE_FIXTURE_RESPONSE_SIZE_INVALID'
    }
    try { $document = [Text.Encoding]::UTF8.GetString($Body) | ConvertFrom-Json -Depth 32 }
    catch { throw 'REFERENCE_FIXTURE_JSON_INVALID' }
    $features = @($document.features)
    if ($features.Count -ne 1) { throw 'REFERENCE_FIXTURE_CARDINALITY_INVALID' }
    $featureId = [string]$features[0].id
    if ($featureId -notmatch '^[A-Za-z0-9_.:-]{1,256}$') {
        throw 'REFERENCE_FIXTURE_IDENTIFIER_INVALID'
    }
    return $featureId
}

function New-StoredQueryLockFixtureSql([string]$Schema, [string]$Prefix) {
    if ($Schema -notmatch '^tastegeo_diff_runner_[a-z0-9_]{1,39}$' -or
        $Prefix -notmatch '^[a-z][a-z0-9_]{0,30}$') {
        throw 'LOCK_FIXTURE_IDENTIFIER_INVALID'
    }
    return @"
CREATE SCHEMA $Schema;
CREATE TABLE $Schema.${Prefix}_tokens (token text PRIMARY KEY, owner text NOT NULL, duration_seconds bigint NOT NULL CHECK (duration_seconds > 0), expires_at timestamptz NOT NULL);
CREATE TABLE $Schema.${Prefix}_features (type_name text NOT NULL, feature_id text NOT NULL, token text NOT NULL REFERENCES $Schema.${Prefix}_tokens(token) ON DELETE CASCADE, owner text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));
CREATE TABLE $Schema.${Prefix}_mutations (type_name text NOT NULL, feature_id text NOT NULL, permit_id text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));
CREATE INDEX ${Prefix}_tokens_expires_idx ON $Schema.${Prefix}_tokens (expires_at);
CREATE INDEX ${Prefix}_features_expires_idx ON $Schema.${Prefix}_features (expires_at);
CREATE INDEX ${Prefix}_mutations_expires_idx ON $Schema.${Prefix}_mutations (expires_at);
CREATE INDEX ${Prefix}_mutations_permit_idx ON $Schema.${Prefix}_mutations (permit_id);
"@
}

function Get-StoredQueryLockCleanupSql([string]$Schema) {
    if ($Schema -notmatch '^tastegeo_diff_runner_[a-z0-9_]{1,39}$') {
        throw 'LOCK_FIXTURE_IDENTIFIER_INVALID'
    }
    return "DROP SCHEMA IF EXISTS $Schema CASCADE"
}

function Invoke-SelfTest {
    $expected = [pscustomobject]@{ Status=400; Root='ExceptionReport';
        Code='InvalidParameterValue'; Locator='STOREDQUERY_ID'; LockIdentifierPresent=$false }
    $changed = $expected.PSObject.Copy(); $changed.Locator = 'REQUEST'
    $pass = @(1..2 | ForEach-Object { [pscustomobject]@{ ReferenceExpected=$true;
                CandidateExpected=$true; MediaExact=$true; BodyExact=$true } })
    $fail = @($pass | ForEach-Object { $_.PSObject.Copy() }); $fail[1].BodyExact = $false
    $schema = 'tastegeo_diff_runner_1_deadbeef'
    if (-not (Test-ExpectedStoredQueryLockDecision $expected) -or
        (Test-ExpectedStoredQueryLockDecision $changed) -or
        -not (Test-StoredQueryLockDecision $pass) -or
        (Test-StoredQueryLockDecision $fail) -or
        (New-StoredQueryLockFixtureSql $schema 'locks') -notmatch 'CREATE SCHEMA' -or
        (Get-StoredQueryLockCleanupSql $schema) -notmatch '^DROP SCHEMA IF EXISTS') {
        throw 'GET_FEATURE_WITH_LOCK_STORED_QUERY_DIFFERENTIAL_SELF_TEST_FAILED'
    }
    Write-Output 'GET_FEATURE_WITH_LOCK_STORED_QUERY_DIFFERENTIAL_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$settings = Get-DifferentialSettings $EnvFile @(
    'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'REFERENCE_ADMIN_AUTHORIZATION',
    'TASTEGEO_DIFF_READER_TOKEN', 'TASTEGEO_DIFF_ADMIN_TOKEN',
    'GEOSERVER_DATA_DIR', 'POSTGIS_URL')
if ([string]$settings.REFERENCE_READER_AUTHORIZATION -ceq
        [string]$settings.REFERENCE_ADMIN_AUTHORIZATION -or
    [string]$settings.TASTEGEO_DIFF_READER_TOKEN -ceq
        [string]$settings.TASTEGEO_DIFF_ADMIN_TOKEN) {
    throw 'DIFFERENTIAL_IDENTITIES_NOT_DISTINCT'
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) { throw 'CANDIDATE_BINARY_UNAVAILABLE' }
$candidateBinary = (Resolve-Path -LiteralPath $CandidateBinaryPath).Path
Assert-DifferentialReleaseBinding $candidateBinary ([bool]$RequireReleaseEvidence)
$referenceUri = Get-DifferentialReferenceUri ([string]$settings.REFERENCE_URL)

$client = New-DifferentialHttpClient 30
$candidate = $null
$schemaCreated = $false
$lockPrefix = 'locks'
$lockSchema = 'tastegeo_diff_runner_{0}_{1}' -f $PID,
    [guid]::NewGuid().ToString('N').Substring(0, 8)
$psqlPath = Get-DifferentialPsqlPath
$postgresEnvironment = ConvertFrom-DifferentialPostgisUrl ([string]$settings.POSTGIS_URL)
try {
    $readPath = 'wfs?' + (ConvertTo-DifferentialQuery @{ SERVICE='WFS'; VERSION='2.0.0';
            REQUEST='GetFeature'; TYPENAMES='tastegeo_diff:postgis_fixture'; COUNT='1';
            OUTPUTFORMAT='application/json' })
    $read = Invoke-DifferentialRequest $client $referenceUri $readPath `
        ([string]$settings.REFERENCE_READER_AUTHORIZATION)
    if ($read.Status -ne 200) { throw 'REFERENCE_FIXTURE_READ_FAILED' }
    $featureId = Get-BoundedReferenceFeatureId $read.Body

    Invoke-DifferentialPsql $psqlPath $postgresEnvironment `
        (New-StoredQueryLockFixtureSql $lockSchema $lockPrefix)
    $schemaCreated = $true
    $candidate = Start-DifferentialCandidate $candidateBinary $settings `
        $StartupTimeoutSeconds @{ GEOSERVER_RS_LOCK_SCHEMA=$lockSchema;
            GEOSERVER_RS_LOCK_PREFIX=$lockPrefix }

    $storedQueryId = 'http://www.opengis.net/def/query/OGC-WFS/0/GetFeatureById'
    $kvp = 'wfs?' + (ConvertTo-DifferentialQuery @{ SERVICE='WFS'; VERSION='2.0.0';
            REQUEST='GetFeatureWithLock'; STOREDQUERY_ID=$storedQueryId; ID=$featureId;
            EXPIRY='1'; LOCKACTION='ALL' })
    $escapedFeatureId = [Security.SecurityElement]::Escape($featureId)
    $postBody = '<?xml version="1.0" encoding="UTF-8"?>' +
        '<wfs:GetFeatureWithLock service="WFS" version="2.0.0" expiry="1" ' +
        'lockAction="ALL" xmlns:wfs="http://www.opengis.net/wfs/2.0">' +
        '<wfs:StoredQuery id="' + $storedQueryId + '"><wfs:Parameter name="ID">' +
        $escapedFeatureId + '</wfs:Parameter></wfs:StoredQuery></wfs:GetFeatureWithLock>'
    $cases = @(
        [pscustomobject]@{ Id='kvp-get'; Method='GET'; Path=$kvp; Body='' },
        [pscustomobject]@{ Id='xml-post'; Method='POST'; Path='wfs'; Body=$postBody })
    $results = [Collections.Generic.List[object]]::new()
    for ($index = 0; $index -lt $cases.Count; $index++) {
        $case = $cases[$index]
        $reference = Invoke-DifferentialRequest $client $referenceUri $case.Path `
            ([string]$settings.REFERENCE_ADMIN_AUTHORIZATION) $case.Method $case.Body
        $candidateResponse = Invoke-DifferentialRequest $client $candidate.Uri $case.Path `
            ("Bearer $([string]$settings.TASTEGEO_DIFF_ADMIN_TOKEN)") `
            $case.Method $case.Body
        $referenceDecision = Read-StoredQueryLockDecision $reference.Body `
            $reference.Status $reference.MediaType
        $candidateDecision = Read-StoredQueryLockDecision $candidateResponse.Body `
            $candidateResponse.Status $candidateResponse.MediaType
        $result = [pscustomobject]@{
            ReferenceExpected = Test-ExpectedStoredQueryLockDecision $referenceDecision
            CandidateExpected = Test-ExpectedStoredQueryLockDecision $candidateDecision
            MediaExact = $reference.MediaType -ceq $candidateResponse.MediaType
            BodyExact = Invoke-DifferentialSemanticComparison 'ogc-exception' `
                $reference.Body $candidateResponse.Body $candidate.Temporary
        }
        $results.Add($result)
        Write-Output (("GET_FEATURE_WITH_LOCK_STORED_QUERY_RESULT INDEX={0:000} " +
            "ID={1} REFERENCE_EXPECTED={2} CANDIDATE_EXPECTED={3} " +
            "MEDIA_EXACT={4} BODY_EXACT={5}") -f ($index + 1), $case.Id,
            $result.ReferenceExpected.ToString().ToLowerInvariant(),
            $result.CandidateExpected.ToString().ToLowerInvariant(),
            $result.MediaExact.ToString().ToLowerInvariant(),
            $result.BodyExact.ToString().ToLowerInvariant())
    }
    Write-Output 'GET_FEATURE_WITH_LOCK_STORED_QUERY_CASES=2'
    if (-not (Test-StoredQueryLockDecision @($results))) {
        Write-Output 'GET_FEATURE_WITH_LOCK_STORED_QUERY_DIFFERENTIAL_GATE=FAIL'
        exit 5
    }
    Write-Output 'GET_FEATURE_WITH_LOCK_STORED_QUERY_DIFFERENTIAL_GATE=PASS'
} finally {
    Stop-DifferentialCandidate $candidate
    if ($schemaCreated) {
        Invoke-DifferentialPsql $psqlPath $postgresEnvironment `
            (Get-StoredQueryLockCleanupSql $lockSchema)
    }
    $client.Dispose()
}
