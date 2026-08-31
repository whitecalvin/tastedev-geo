param(
    [Parameter(Mandatory)] [string]$CandidateBinary,
    [Parameter(Mandatory)] [string]$RuntimeDirectory,
    [Parameter(Mandatory)] [string]$PostgisContainer,
    [ValidateRange(1024, 65535)] [int]$CandidatePort,
    [ValidatePattern('^[a-z][a-z0-9_]{2,62}$')] [string]$LockSchema
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Write-Checkpoint([string]$Path, [hashtable]$Value) {
    if (Test-Path -LiteralPath $Path) { throw 'lifecycle checkpoint already exists' }
    $json = ($Value | ConvertTo-Json -Depth 8) + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Wait-CandidateReady([Diagnostics.Process]$Process, [string]$BaseUrl) {
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($Process.HasExited) { throw 'candidate exited during readiness' }
        try {
            $probe = Invoke-WebRequest -UseBasicParsing -SkipHttpErrorCheck `
                -Uri "$BaseUrl/health/ready" -TimeoutSec 2
            if ([int]$probe.StatusCode -eq 200) { return }
        } catch { }
        Start-Sleep -Milliseconds 250
    }
    throw 'candidate readiness timeout'
}

$binary = [IO.Path]::GetFullPath($CandidateBinary)
$runtime = [IO.Path]::GetFullPath($RuntimeDirectory)
$dataDirectory = Join-Path $runtime 'data_dir'
$historyPath = Join-Path $runtime 'history\feature-history.json'
$cacheDirectory = Join-Path $runtime 'cache'
$statePath = Join-Path $runtime 'state\runtime-state.json'
$logDirectory = Join-Path $runtime 'logs'
$resultDirectory = Join-Path $runtime 'results'
$checkpointPath = Join-Path $resultDirectory 'native-lifecycle-checkpoint.json'

foreach ($path in @($binary, $historyPath)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw 'required file is unavailable' }
}
foreach ($path in @($runtime, $dataDirectory, $cacheDirectory, $logDirectory, $resultDirectory)) {
    if (-not (Test-Path -LiteralPath $path -PathType Container)) {
        throw 'required directory is unavailable'
    }
}
if (Test-Path -LiteralPath $checkpointPath) { throw 'lifecycle checkpoint already exists' }
if (Get-NetTCPConnection -LocalPort $CandidatePort -State Listen -ErrorAction SilentlyContinue) {
    throw 'candidate port is already in use'
}

$schemaCount = (& docker exec $PostgisContainer psql -U cite -d cite_wfs20 -At -c `
    "SELECT count(*) FROM information_schema.schemata WHERE schema_name='$LockSchema';").Trim()
if ($LASTEXITCODE -ne 0 -or $schemaCount -cne '0') {
    throw 'candidate lock schema is not zero-state'
}
& docker exec $PostgisContainer psql -U cite -d cite_wfs20 -v ON_ERROR_STOP=1 `
    -c "CREATE SCHEMA $LockSchema AUTHORIZATION cite;" *> $null
if ($LASTEXITCODE -ne 0) { throw 'candidate lock schema creation failed' }
$lockMigration = @"
CREATE TABLE $LockSchema.wfs_tokens (token text PRIMARY KEY, owner text NOT NULL, duration_seconds bigint NOT NULL CHECK (duration_seconds > 0), expires_at timestamptz NOT NULL);
CREATE TABLE $LockSchema.wfs_features (type_name text NOT NULL, feature_id text NOT NULL, token text NOT NULL REFERENCES $LockSchema.wfs_tokens(token) ON DELETE CASCADE, owner text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));
CREATE TABLE $LockSchema.wfs_mutations (type_name text NOT NULL, feature_id text NOT NULL, permit_id text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));
CREATE INDEX wfs_tokens_expires_idx ON $LockSchema.wfs_tokens (expires_at);
CREATE INDEX wfs_features_expires_idx ON $LockSchema.wfs_features (expires_at);
CREATE INDEX wfs_mutations_expires_idx ON $LockSchema.wfs_mutations (expires_at);
CREATE INDEX wfs_mutations_permit_idx ON $LockSchema.wfs_mutations (permit_id);
"@
& docker exec $PostgisContainer psql -U cite -d cite_wfs20 -v ON_ERROR_STOP=1 `
    -c $lockMigration *> $null
if ($LASTEXITCODE -ne 0) { throw 'candidate lock table migration failed' }

[xml]$store = Get-Content -LiteralPath `
    (Join-Path $dataDirectory 'workspaces\sf\sf\datastore.xml') -Raw
$parameters = @{}
foreach ($entry in $store.dataStore.connectionParameters.entry) {
    $parameters[[string]$entry.key] = [string]$entry.InnerText
}
foreach ($required in @('user', 'passwd', 'database')) {
    if ([string]::IsNullOrWhiteSpace([string]$parameters[$required])) {
        throw 'candidate datastore input is incomplete'
    }
}
$user = [Uri]::EscapeDataString([string]$parameters.user)
$password = [Uri]::EscapeDataString([string]$parameters.passwd)
$database = [Uri]::EscapeDataString([string]$parameters.database)
$connection = "postgresql://${user}:${password}@127.0.0.1:15446/${database}?sslmode=disable"
$readerToken = [Convert]::ToBase64String(
    [Security.Cryptography.RandomNumberGenerator]::GetBytes(32)
).TrimEnd('=').Replace('+', '-').Replace('/', '_')
$adminToken = [Convert]::ToBase64String(
    [Security.Cryptography.RandomNumberGenerator]::GetBytes(32)
).TrimEnd('=').Replace('+', '-').Replace('/', '_')
$baseUrl = "http://127.0.0.1:$CandidatePort"
$processEnvironment = @{
    GEOSERVER_DATA_DIR = $dataDirectory
    POSTGIS_URL = $connection
    GEOSERVER_RS_LISTEN_ADDRESS = "127.0.0.1:$CandidatePort"
    GEOSERVER_RS_ONLINE_RESOURCE = "$baseUrl/ows"
    GEOSERVER_RS_FEATURE_HISTORY_PATH = $historyPath
    GEOSERVER_RS_TILE_CACHE_DIR = $cacheDirectory
    GEOSERVER_RS_STATE_PATH = $statePath
    GEOSERVER_RS_LOCK_SCHEMA = $LockSchema
    GEOSERVER_RS_LOCK_PREFIX = 'wfs'
    GEOSERVER_RS_BEARER_TOKEN = $readerToken
    GEOSERVER_RS_ADMIN_BEARER_TOKEN = $adminToken
}

function Start-Candidate([string]$Phase) {
    $stdout = Join-Path $logDirectory "candidate-$Phase.stdout.log"
    $stderr = Join-Path $logDirectory "candidate-$Phase.stderr.log"
    if ((Test-Path -LiteralPath $stdout) -or (Test-Path -LiteralPath $stderr)) {
        throw 'candidate phase log already exists'
    }
    Start-Process -FilePath $binary -PassThru -WindowStyle Hidden `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr `
        -Environment $processEnvironment
}

$phase = 'first-start'
$first = $null
$second = $null
try {
    $first = Start-Candidate 'phase1'
    Wait-CandidateReady $first $baseUrl

    $readerHeaders = @{ Authorization = "Bearer $readerToken" }
    $adminHeaders = @{ Authorization = "Bearer $adminToken" }
    $phase = 'capabilities'
    $capabilities = Invoke-WebRequest -UseBasicParsing `
        -Uri "$baseUrl/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0" `
        -Headers $readerHeaders -TimeoutSec 20
    if ([int]$capabilities.StatusCode -ne 200 -or
        $capabilities.Content -notmatch 'ImplementsFeatureVersioning' -or
        $capabilities.Content -notmatch 'ImplementsVersionNav') {
        throw 'candidate feature-version capabilities unavailable'
    }

    $phase = 'transaction'
    $transaction = @'
<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:sf="http://cite.opengeospatial.org/gmlsf" service="WFS" version="2.0.0"><wfs:Update typeName="sf:PrimitiveGeoFeature"><wfs:Property><wfs:ValueReference>name</wfs:ValueReference><wfs:Value>TasteGeo durable history probe</wfs:Value></wfs:Property><fes:Filter><fes:ResourceId rid="PrimitiveGeoFeature.f001"/></fes:Filter></wfs:Update></wfs:Transaction>
'@
    $transactionResponse = Invoke-WebRequest -UseBasicParsing -Uri "$baseUrl/wfs" `
        -Method Post -Headers $adminHeaders -ContentType 'application/xml' `
        -Body $transaction -TimeoutSec 30
    if ([int]$transactionResponse.StatusCode -ne 200 -or
        $transactionResponse.Content -notmatch 'previousRid="PrimitiveGeoFeature\.f001"') {
        throw 'candidate durable history transaction semantics failed'
    }
    $history = Get-Content -LiteralPath $historyPath -Raw | ConvertFrom-Json -Depth 32
    if (@($history.chains).Count -lt 1) { throw 'candidate feature history was not persisted' }
    $historyDigestBefore = (Get-FileHash -LiteralPath $historyPath -Algorithm SHA256).Hash

    $phase = 'planned-restart'
    Stop-Process -Id $first.Id -Force
    [void]$first.WaitForExit(10000)
    $phase = 'restart'
    $second = Start-Candidate 'phase2'
    Wait-CandidateReady $second $baseUrl

    $phase = 'recovery-query'
    $query = @'
<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:sf="http://cite.opengeospatial.org/gmlsf" service="WFS" version="2.0.0"><wfs:Query typeNames="sf:PrimitiveGeoFeature"><fes:Filter><fes:ResourceId rid="PrimitiveGeoFeature.f001" version="NEXT"/></fes:Filter></wfs:Query></wfs:GetFeature>
'@
    $recovered = Invoke-WebRequest -UseBasicParsing -Uri "$baseUrl/wfs" -Method Post `
        -Headers $readerHeaders -ContentType 'application/xml' -Body $query -TimeoutSec 30
    if ([int]$recovered.StatusCode -ne 200 -or
        $recovered.Content -match 'numberMatched="0"' -or
        $recovered.Content -notmatch 'state="valid"') {
        throw 'candidate history recovery query failed'
    }
    $historyDigestAfter = (Get-FileHash -LiteralPath $historyPath -Algorithm SHA256).Hash
    if ($historyDigestBefore -cne $historyDigestAfter) {
        throw 'candidate history changed during read-only recovery'
    }

    $binaryDigest = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash.ToLowerInvariant()
    Write-Checkpoint $checkpointPath ([ordered]@{
        schema_version = 1
        status = 'pass'
        release_eligible = $false
        candidate_process_id = $second.Id
        candidate_port = $CandidatePort
        first_start_ready = $true
        feature_version_capabilities = $true
        transaction_previous_rid = $true
        history_chain_count = @($history.chains).Count
        restart_ready = $true
        next_navigation_recovered = $true
        history_digest_stable_across_restart_read = $true
        binary_digest = "sha256:$binaryDigest"
        shared_data_dir_used = $false
    })
    Write-Output "WFS20_NATIVE_LIFECYCLE=PASS"
    Write-Output "CANDIDATE_PROCESS_ID=$($second.Id)"
    Write-Output "CANDIDATE_PORT=$CandidatePort"
} catch {
    if ($null -ne $first -and -not $first.HasExited) { Stop-Process -Id $first.Id -Force }
    if ($null -ne $second -and -not $second.HasExited) { Stop-Process -Id $second.Id -Force }
    Write-Checkpoint $checkpointPath ([ordered]@{
        schema_version = 1
        status = 'failed'
        release_eligible = $false
        phase = $phase
        reason = 'native lifecycle gate failed'
        automatic_retry = $false
    })
    throw "native lifecycle gate failed at $phase"
}
