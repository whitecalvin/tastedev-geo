param(
    [Parameter(Mandatory)] [string]$CandidateBinary,
    [Parameter(Mandatory)] [string]$RuntimeDirectory,
    [Parameter(Mandatory)] [string]$PostgisContainer,
    [Parameter(Mandatory)]
    [ValidatePattern('^[a-z][a-z0-9_]{2,62}$')] [string]$DatabaseName,
    [Parameter(Mandatory)]
    [ValidatePattern('^[a-z][a-z0-9_]{2,62}$')] [string]$LockSchema,
    [Parameter(Mandatory)] [string]$PostgisInitScript,
    [ValidateRange(1024, 65535)] [int]$PostgisPort,
    [ValidateSet('wfs20', 'wmts10')] [string]$Profile,
    [ValidatePattern('^[a-z0-9][a-z0-9._-]{0,63}$')] [string]$DiagnosticLabel,
    [switch]$ApplyLockMigration,
    [switch]$Wfs202ExecutionProfile
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$forwarderPath = Join-Path $PSScriptRoot 'invoke-ogc-cite-auth-forwarder.ps1'
$ownedEnvironmentPath = Join-Path $PSScriptRoot 'owned-candidate-environment.ps1'
. $ownedEnvironmentPath
. (Join-Path $PSScriptRoot 'ogc-cite-preflight-diagnostics.ps1')
. (Join-Path $PSScriptRoot 'ogc-cite-attempt-runtime.ps1')
. (Join-Path $PSScriptRoot 'ogc-cite-capability-inventory.ps1')
$cardinalityPolicyPath = Join-Path (Split-Path -Parent $PSScriptRoot) `
    'docs\ogc-cite-exact-v013-cardinality-policy.json'
$cardinalityPolicy = Get-Content -LiteralPath $cardinalityPolicyPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16

function Get-FreeLoopbackPort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    try { ([Net.IPEndPoint]$listener.LocalEndpoint).Port } finally { $listener.Stop() }
}

function New-Token {
    [Convert]::ToBase64String(
        [Security.Cryptography.RandomNumberGenerator]::GetBytes(32)
    ).TrimEnd('=').Replace('+', '-').Replace('/', '_')
}

function Wait-Ready([Diagnostics.Process]$Process, [string]$Url) {
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($Process.HasExited) { throw 'preflight process exited during readiness' }
        try {
            $probe = Invoke-WebRequest -Uri $Url -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$probe.StatusCode -eq 200) { return }
        } catch { }
        Start-Sleep -Milliseconds 200
    }
    throw 'preflight readiness timeout'
}

$binary = (Get-Item -LiteralPath ([IO.Path]::GetFullPath($CandidateBinary)) -Force)
$runtime = Resolve-OgcCiteAttemptRuntimeDirectory $RuntimeDirectory
$init = (Get-Item -LiteralPath ([IO.Path]::GetFullPath($PostgisInitScript)) -Force)
foreach ($item in @($binary, $runtime, $init)) {
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'preflight input is linked or invalid'
    }
}
if ($binary.PSIsContainer -or -not $runtime.PSIsContainer -or $init.PSIsContainer) {
    throw 'preflight input type is invalid'
}
$dataDirectory = Join-Path $runtime.FullName 'data_dir'
$historyPath = Join-Path $runtime.FullName 'history\feature-history.json'
$cacheDirectory = Join-Path $runtime.FullName 'cache'
$statePath = Join-Path $runtime.FullName 'state\runtime-state.json'
$diagnosticDirectory = Join-Path $runtime.FullName 'logs'
if (-not [string]::IsNullOrWhiteSpace($DiagnosticLabel)) {
    $diagnosticDirectory = Join-Path $diagnosticDirectory $DiagnosticLabel
    if (Test-Path -LiteralPath $diagnosticDirectory) {
        throw 'preflight diagnostic directory already exists'
    }
    [IO.Directory]::CreateDirectory($diagnosticDirectory) | Out-Null
}
foreach ($path in @($dataDirectory, $cacheDirectory)) {
    if (-not (Test-Path -LiteralPath $path -PathType Container)) {
        throw 'preflight runtime directory is incomplete'
    }
}
if (-not (Test-Path -LiteralPath $historyPath -PathType Leaf)) {
    throw 'preflight feature history is missing'
}
$history = Get-Content -LiteralPath $historyPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 32
if ([int]$history.schema_version -ne 1 -or $history.chains -isnot [Array]) {
    throw 'preflight feature history contract is invalid'
}
$historyBefore = (Get-FileHash -LiteralPath $historyPath -Algorithm SHA256).Hash
$binaryBefore = (Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash

$initText = Get-Content -LiteralPath $init.FullName -Raw -Encoding UTF8
$credential = [Text.RegularExpressions.Regex]::Match($initText,
    "CREATE USER\s+([A-Za-z_][A-Za-z0-9_]*)\s+PASSWORD\s+'([^']+)';",
    [Text.RegularExpressions.RegexOptions]::IgnoreCase)
if (-not $credential.Success) { throw 'preflight PostGIS fixture identity is invalid' }
$databaseUser = $credential.Groups[1].Value
$databasePassword = $credential.Groups[2].Value
$connection = 'postgresql://' + [Uri]::EscapeDataString($databaseUser) + ':' +
    [Uri]::EscapeDataString($databasePassword) + '@127.0.0.1:' + $PostgisPort + '/' +
    [Uri]::EscapeDataString($DatabaseName) + '?sslmode=disable'

if ($ApplyLockMigration) {
    $existingSchema = (& docker exec $PostgisContainer psql -U $databaseUser `
            -d $DatabaseName -At -c `
            "SELECT count(*) FROM pg_namespace WHERE nspname='$LockSchema';").Trim()
    if ($LASTEXITCODE -ne 0 -or $existingSchema -cne '0') {
        throw 'preflight lock migration requires a zero-state schema'
    }
    $migration = @"
BEGIN;
CREATE SCHEMA "$LockSchema" AUTHORIZATION "$databaseUser";
CREATE TABLE "$LockSchema"."wfs_tokens" (token text PRIMARY KEY, owner text NOT NULL, duration_seconds bigint NOT NULL CHECK (duration_seconds > 0), expires_at timestamptz NOT NULL);
CREATE TABLE "$LockSchema"."wfs_features" (type_name text NOT NULL, feature_id text NOT NULL, token text NOT NULL REFERENCES "$LockSchema"."wfs_tokens"(token) ON DELETE CASCADE, owner text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));
CREATE TABLE "$LockSchema"."wfs_mutations" (type_name text NOT NULL, feature_id text NOT NULL, permit_id text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));
CREATE INDEX "wfs_tokens_expires_idx" ON "$LockSchema"."wfs_tokens" (expires_at);
CREATE INDEX "wfs_features_expires_idx" ON "$LockSchema"."wfs_features" (expires_at);
CREATE INDEX "wfs_mutations_expires_idx" ON "$LockSchema"."wfs_mutations" (expires_at);
CREATE INDEX "wfs_mutations_permit_idx" ON "$LockSchema"."wfs_mutations" (permit_id);
COMMIT;
"@
    $migration | & docker exec -i $PostgisContainer psql -v ON_ERROR_STOP=1 `
        -U $databaseUser -d $DatabaseName | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'preflight lock migration failed' }
}

$lockVerification = (& docker exec $PostgisContainer psql -U $databaseUser `
        -d $DatabaseName -At -c @"
SELECT
  (SELECT count(*) FROM information_schema.tables
   WHERE table_schema='$LockSchema'
     AND table_name IN ('wfs_tokens','wfs_features','wfs_mutations'))::text
  || ':' ||
  (SELECT count(*) FROM pg_constraint
   WHERE conrelid='"$LockSchema"."wfs_features"'::regclass
     AND confrelid='"$LockSchema"."wfs_tokens"'::regclass
     AND contype='f' AND confdeltype='c')::text;
"@).Trim()
if ($LASTEXITCODE -ne 0 -or $lockVerification -cne '3:1') {
    throw 'preflight lock binding is incomplete'
}

$backendPort = Get-FreeLoopbackPort
$publicPort = Get-FreeLoopbackPort
while ($publicPort -eq $backendPort) { $publicPort = Get-FreeLoopbackPort }
$backendBase = "http://127.0.0.1:$backendPort"
$publicBase = "http://127.0.0.1:$publicPort"
$readerToken = New-Token
$adminToken = New-Token
$candidate = $null
$forwarder = $null
$candidateOut = $null
$candidateErr = $null
$preflightCompleted = $false
try {
    $start = [Diagnostics.ProcessStartInfo]::new()
    Reset-OwnedCandidateEnvironment $start
    $start.FileName = $binary.FullName
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['GEOSERVER_DATA_DIR'] = $dataDirectory
    $start.Environment['POSTGIS_URL'] = $connection
    $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$backendPort"
    $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$publicBase/ows"
    $start.Environment['GEOSERVER_RS_FEATURE_HISTORY_PATH'] = $historyPath
    $start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $cacheDirectory
    $start.Environment['GEOSERVER_RS_STATE_PATH'] = $statePath
    $start.Environment['GEOSERVER_RS_LOCK_SCHEMA'] = $LockSchema
    $start.Environment['GEOSERVER_RS_LOCK_PREFIX'] = 'wfs'
    $start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = $readerToken
    $start.Environment['GEOSERVER_RS_ADMIN_BEARER_TOKEN'] = $adminToken
    if ($Wfs202ExecutionProfile) {
        if ($Profile -cne 'wfs20') {
            throw 'WFS 2.0.2 profile is restricted to WFS 2.0 preflight'
        }
        $start.Environment['GEOSERVER_RS_WFS_202'] = 'true'
    }
    $candidate = [Diagnostics.Process]::new()
    $candidate.StartInfo = $start
    if (-not $candidate.Start()) { throw 'preflight candidate failed to start' }
    $candidateOut = $candidate.StandardOutput.ReadToEndAsync()
    $candidateErr = $candidate.StandardError.ReadToEndAsync()
    Wait-Ready $candidate "$backendBase/health/ready"

    $unauthorized = Invoke-WebRequest -Uri `
        "$backendBase/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0" `
        -TimeoutSec 10 -SkipHttpErrorCheck
    if ([int]$unauthorized.StatusCode -notin @(401, 403)) {
        throw 'preflight candidate did not reject anonymous service access'
    }

    $proxy = [Diagnostics.ProcessStartInfo]::new()
    $proxy.FileName = (Get-Command pwsh -ErrorAction Stop).Source
    $proxy.UseShellExecute = $false
    $proxy.CreateNoWindow = $true
    $proxy.RedirectStandardOutput = $true
    $proxy.RedirectStandardError = $true
    $proxy.Environment['TASTEGEO_CITE_FORWARD_AUTHORIZATION'] = "Bearer $readerToken"
    $proxy.Environment['TASTEGEO_CITE_FORWARD_ADMIN_AUTHORIZATION'] = "Bearer $adminToken"
    foreach ($argument in @('-NoProfile', '-File', $forwarderPath, '-ListenPort',
            [string]$publicPort, '-UpstreamBase', $backendBase)) {
        [void]$proxy.ArgumentList.Add($argument)
    }
    $forwarder = [Diagnostics.Process]::new()
    $forwarder.StartInfo = $proxy
    if (-not $forwarder.Start()) { throw 'preflight forwarder failed to start' }
    $forwarderOut = $forwarder.StandardOutput.ReadToEndAsync()
    $forwarderErr = $forwarder.StandardError.ReadToEndAsync()
    Wait-Ready $forwarder "$publicBase/health/ready"

    $profileVersion = if ($Wfs202ExecutionProfile) { '2.0.2' } else { '2.0.0' }
    $wfs = Invoke-WebRequest -Uri `
        "$publicBase/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=$profileVersion" `
        -TimeoutSec 20 -SkipHttpErrorCheck
    if ([int]$wfs.StatusCode -ne 200 -or $wfs.Content -notmatch 'WFS_Capabilities' -or
        $wfs.Content -notmatch ('version="' + [regex]::Escape($profileVersion) + '"')) {
        throw 'preflight authenticated WFS forwarding failed'
    }
    $hits = Invoke-WebRequest -Uri `
        "$publicBase/wfs?SERVICE=WFS&VERSION=$profileVersion&REQUEST=GetFeature&TYPENAMES=sf%3APrimitiveGeoFeature&RESULTTYPE=hits" `
        -TimeoutSec 20 -SkipHttpErrorCheck
    if ([int]$hits.StatusCode -ne 200 -or $hits.Content -notmatch 'numberMatched') {
        throw 'preflight authenticated PostGIS feature binding failed'
    }
    if ($Profile -ceq 'wfs20') {
        foreach ($wmsVersion in @('1.1.1', '1.3.0')) {
            $wms = Invoke-WebRequest -Uri `
                "$publicBase/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=$wmsVersion" `
                -TimeoutSec 20 -SkipHttpErrorCheck
            if ([int]$wms.StatusCode -ne 200) {
                throw "preflight WMS $wmsVersion capability request failed"
            }
            Assert-OgcWmsCapabilityInventory -Content $wms.Content `
                -Version $wmsVersion -Policy $cardinalityPolicy | Out-Null
        }
        # TEAM Engine keeps the original GetCapabilities query on XML POSTs. These requests prove
        # that the body operation, not that stale query, selects the administrator credential.
        $citeEndpoint = "$publicBase/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0"
        $invalidInsert = @'
<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0">
  <wfs:Insert xmlns:gml="http://www.opengis.net/gml/3.2">
    <tns:Airport xmlns:tns="http://example.org" gml:id="YVR">
      <gml:identifier codeSpace="http://www.iata.org/">YVR</gml:identifier>
      <gml:name>Vancouver International Airport</gml:name>
    </tns:Airport>
  </wfs:Insert>
</wfs:Transaction>
'@
        $invalid = Invoke-WebRequest -Uri $citeEndpoint -Method Post -ContentType 'application/xml' `
            -Body $invalidInsert -TimeoutSec 20 -SkipHttpErrorCheck
        Write-OgcCiteHttpObservation -OutputDirectory $diagnosticDirectory `
            -Label 'invalid-feature-insert' -StatusCode ([int]$invalid.StatusCode) `
            -Content $invalid.Content
        if ([int]$invalid.StatusCode -ne 400 -or $invalid.Content -notmatch 'InvalidValue') {
            throw 'preflight CITE invalid-feature administrator forwarding failed'
        }

        $queryId = 'urn:tastegeo:preflight:GetFeatureByType'
        $createStoredQuery = @'
<wfs:CreateStoredQuery xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0">
  <wfs:StoredQueryDefinition id="urn:tastegeo:preflight:GetFeatureByType">
    <wfs:Title>Preflight by type</wfs:Title>
    <wfs:Parameter name="typeName" type="xsd:QName"/>
    <wfs:QueryExpressionText returnFeatureTypes="" language="urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression" isPrivate="false">
      <wfs:Query typeNames="${typeName}"/>
    </wfs:QueryExpressionText>
  </wfs:StoredQueryDefinition>
</wfs:CreateStoredQuery>
'@
        $created = Invoke-WebRequest -Uri $citeEndpoint -Method Post -ContentType 'application/xml' `
            -Body $createStoredQuery -TimeoutSec 20 -SkipHttpErrorCheck
        if ([int]$created.StatusCode -ne 200 -or
            $created.Content -notmatch 'CreateStoredQueryResponse') {
            throw 'preflight CITE stored-query create forwarding failed'
        }
        $dropStoredQuery = "<wfs:DropStoredQuery xmlns:wfs=`"http://www.opengis.net/wfs/2.0`" " +
            "service=`"WFS`" version=`"2.0.0`" id=`"$queryId`"/>"
        $dropped = Invoke-WebRequest -Uri $citeEndpoint -Method Post -ContentType 'application/xml' `
            -Body $dropStoredQuery -TimeoutSec 20 -SkipHttpErrorCheck
        if ([int]$dropped.StatusCode -ne 200 -or
            $dropped.Content -notmatch 'DropStoredQueryResponse') {
            throw 'preflight CITE stored-query drop forwarding failed'
        }
    }
    if ($Profile -ceq 'wmts10') {
        $wmts = Invoke-WebRequest -Uri `
            "$publicBase/gwc/service/wmts?SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0" `
            -TimeoutSec 20 -SkipHttpErrorCheck
        if ([int]$wmts.StatusCode -ne 200 -or
            [regex]::Matches($wmts.Content, '<Dimension>').Count -lt 2) {
            throw 'preflight WMTS two-dimension binding failed'
        }
        if ($wmts.Content -notmatch '<TileMatrixSetLimits>') {
            throw 'preflight WMTS tile-matrix-set limits binding failed'
        }
    }
    $preflightCompleted = $true
} finally {
    if ($null -ne $forwarder) {
        try {
            if (-not $forwarder.HasExited) { $forwarder.Kill($true) }
            $forwarder.WaitForExit(5000) | Out-Null
            $forwarder.Dispose()
        } catch { }
    }
    if ($null -ne $candidate) {
        try {
            if (-not $candidate.HasExited) { $candidate.Kill($true) }
            $candidate.WaitForExit(5000) | Out-Null
            if ($null -ne $candidateOut -and $null -ne $candidateErr) {
                $exitCode = if ($candidate.HasExited) {
                    [Nullable[int]]$candidate.ExitCode
                } else {
                    $null
                }
                $capturedOut = $candidateOut.GetAwaiter().GetResult()
                $capturedErr = $candidateErr.GetAwaiter().GetResult()
                Write-OgcCiteProcessDiagnostics `
                    -OutputDirectory $diagnosticDirectory `
                    -StandardOutput $capturedOut -StandardError $capturedErr `
                    -ExitCode $exitCode `
                    -TerminationReason $(if ($preflightCompleted) {
                            'preflight-complete'
                        } else {
                            'preflight-failed'
                        }) `
                    -Secrets @($connection, $databasePassword, $readerToken, $adminToken)
                $capturedOut = $null
                $capturedErr = $null
            }
        } finally {
            $candidate.Dispose()
        }
    }
    $connection = $null
    $databasePassword = $null
    $readerToken = $null
    $adminToken = $null
}

if ((Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash -cne $binaryBefore -or
    (Get-FileHash -LiteralPath $historyPath -Algorithm SHA256).Hash -cne $historyBefore) {
    throw 'preflight changed immutable binary or zero-state feature history'
}
Write-Output 'OGC_CITE_AUTHENTICATED_FORWARDING_PREFLIGHT=PASS'
if ($Wfs202ExecutionProfile) { Write-Output 'OGC_CITE_WFS202_READINESS=PASS' }
if ($ApplyLockMigration) { Write-Output 'OGC_CITE_LOCK_MIGRATION=APPLIED' }
Write-Output 'OGC_CITE_LOCK_HISTORY_POSTGIS_BINDING_PREFLIGHT=PASS'
