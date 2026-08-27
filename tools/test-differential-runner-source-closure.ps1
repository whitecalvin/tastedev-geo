param([switch]$SelfTest)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$matrixPath = Join-Path $root 'docs\differential-compatibility-matrix.json'
$matrix = Get-Content -LiteralPath $matrixPath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 20

$required = @(
    'tools/test-differential-matrix.ps1',
    'tools/test-differential-case.ps1',
    'tools/differential-runner-common.ps1',
    'tools/test-postgis-reference-differential.ps1'
) + @(
    $matrix.cases | ForEach-Object { [string]$_.runner } | Sort-Object -Unique
)
foreach ($relative in $required) {
    $normalized = $relative.Replace('/', [IO.Path]::DirectorySeparatorChar)
    $path = Join-Path $root $normalized
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "DIFFERENTIAL_RUNNER_SOURCE_MISSING=$relative"
    }
}

$roleRunner = Get-Content -LiteralPath `
    (Join-Path $root 'tools\test-authenticated-role-differential.ps1') -Raw -Encoding UTF8
foreach ($token in @(
        'REFERENCE_READER_AUTHORIZATION', 'REFERENCE_ADMIN_AUTHORIZATION',
        'TASTEGEO_DIFF_READER_TOKEN', 'TASTEGEO_DIFF_ADMIN_TOKEN',
        'ResponseHeadersRead', 'AUTHENTICATED_ROLE_DIFFERENTIAL_CASES=10',
        'AUTHENTICATED_ROLE_DIFFERENTIAL_GATE=PASS')) {
    if (-not $roleRunner.Contains($token, [StringComparison]::Ordinal)) {
        throw "authenticated role runner omits contract: $token"
    }
}

$backendRunner = Get-Content -LiteralPath `
    (Join-Path $root 'tools\test-backend-cancellation-differential.ps1') -Raw -Encoding UTF8
foreach ($token in @(
        'REFERENCE_BACKEND_LOCK_WAIT_OBSERVED=',
        'REFERENCE_BACKEND_DISCONNECT_CANCELLATION=',
        'REFERENCE_BACKEND_FOLLOWUP_RECOVERED=',
        'CANDIDATE_BACKEND_LOCK_WAIT_OBSERVED=',
        'CANDIDATE_BACKEND_DISCONNECT_CANCELLATION=',
        'CANDIDATE_BACKEND_FOLLOWUP_RECOVERED=',
        'TcpClient', 'pg_locks', 'pg_terminate_backend', 'LingerOption',
        'X-TasteGeo-Cancellation-Probe: disconnect',
        'BACKEND_CANCELLATION_DIFFERENTIAL_REQUESTS=4',
        'BACKEND_CANCELLATION_DIFFERENTIAL_GATE=PASS')) {
    if (-not $backendRunner.Contains($token, [StringComparison]::Ordinal)) {
        throw "backend cancellation runner omits contract: $token"
    }
}

$wfsSuccessRunner = Get-Content -LiteralPath `
    (Join-Path $root 'tools\test-wfs-success.ps1') -Raw -Encoding UTF8
foreach ($token in @(
        'WFS_SUCCESS_RESULT INDEX=', 'CAPTURE_COUNT=13',
        'WFS_GEOJSON_SEMANTIC_DIFFERENTIAL=PASS',
        'WFS_GML_SEMANTIC_DIFFERENTIAL=PASS',
        'WFS_FILTERED_PROJECTED_GML_DIFFERENTIAL=PASS',
        'WFS11_GML_SEMANTIC_DIFFERENTIAL=PASS',
        'WFS10_GML_SEMANTIC_DIFFERENTIAL=PASS',
        'WFS_VERSIONED_HITS_SEMANTIC_DIFFERENTIAL=PASS',
        'WFS_VERSIONED_DESCRIBE_SCHEMA_PARITY=PASS')) {
    if (-not $wfsSuccessRunner.Contains($token, [StringComparison]::Ordinal)) {
        throw "WFS success runner omits contract: $token"
    }
}

$wfsBoundaryRunner = Get-Content -LiteralPath `
    (Join-Path $root 'tools\test-wfs-boundary.ps1') -Raw -Encoding UTF8
foreach ($token in @(
        'WFS_BOUNDARY_RESULT INDEX=', 'WFS_BOUNDARY_REQUEST_COUNT=6', 'CAPTURE_COUNT=6',
        'WFS_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS')) {
    if (-not $wfsBoundaryRunner.Contains($token, [StringComparison]::Ordinal)) {
        throw "WFS boundary runner omits contract: $token"
    }
}

$wfsStoredQueryLockRunner = Get-Content -LiteralPath `
    (Join-Path $root 'tools\test-get-feature-with-lock-stored-query-differential.ps1') `
    -Raw -Encoding UTF8
foreach ($token in @(
        'GET_FEATURE_WITH_LOCK_STORED_QUERY_RESULT INDEX=',
        'GET_FEATURE_WITH_LOCK_STORED_QUERY_CASES=2',
        'GET_FEATURE_WITH_LOCK_STORED_QUERY_DIFFERENTIAL_GATE=PASS',
        'STOREDQUERY_ID', 'InvalidParameterValue', 'ExceptionReport')) {
    if (-not $wfsStoredQueryLockRunner.Contains($token, [StringComparison]::Ordinal)) {
        throw "WFS stored-query lock runner omits contract: $token"
    }
}

$wfsSlowReaderRunner = Get-Content -LiteralPath `
    (Join-Path $root 'tools\test-slow-client-recovery.ps1') -Raw -Encoding UTF8
foreach ($token in @(
        'SLOW_CLIENT_RESULT INDEX=', 'ResponseHeadersRead',
        'REFERENCE_FOLLOWUP_RECOVERED=', 'CANDIDATE_FOLLOWUP_RECOVERED=',
        'CAPTURE_COUNT=4', 'SLOW_CLIENT_HTTP_RECOVERY_GATE=PASS')) {
    if (-not $wfsSlowReaderRunner.Contains($token, [StringComparison]::Ordinal)) {
        throw "WFS slow-reader runner omits contract: $token"
    }
}

$wmsImageCommonPath = Join-Path $root 'tools\wms-image-differential-common.ps1'
if (-not (Test-Path -LiteralPath $wmsImageCommonPath -PathType Leaf)) {
    throw 'WMS_IMAGE_DIFFERENTIAL_COMMON_SOURCE_MISSING'
}
$wmsImageCommon = Get-Content -LiteralPath $wmsImageCommonPath -Raw -Encoding UTF8
foreach ($token in @(
        'ResponseHeadersRead', 'Invoke-DifferentialImageComparison',
        'max_changed_fraction', 'max_mean_absolute_error', 'min_ssim',
        'wms-getmap-invalid-layer-blank-png', 'wms-getmap-img-sample-world-png',
        'wms-getmap-arc-sample-world-png', 'wms-legend-arc-sample-rain-png',
        'wms-legend-img-sample-raster-png')) {
    if (-not $wmsImageCommon.Contains($token, [StringComparison]::Ordinal)) {
        throw "WMS image differential common omits contract: $token"
    }
}
foreach ($entry in @(
        @('tools\test-wms-exception-images.ps1','WMS_EXCEPTION_IMAGE_GATE=PASS','CAPTURE_COUNT=1'),
        @('tools\test-wms-images.ps1','WMS_IMAGE_GATE=PASS','CAPTURE_COUNT=2'),
        @('tools\test-wms-colormap-legend.ps1','WMS_COLORMAP_LEGEND_GATE=PASS','CAPTURE_COUNT=1'),
        @('tools\test-wms-rgb-legend.ps1','WMS_RGB_LEGEND_GATE=PASS','CAPTURE_COUNT=1'))) {
    $source = Get-Content -LiteralPath (Join-Path $root $entry[0]) -Raw -Encoding UTF8
    foreach ($token in @('WMS_IMAGE_RESULT INDEX=', $entry[1], $entry[2])) {
        if (-not $source.Contains($token, [StringComparison]::Ordinal)) {
            throw "WMS image runner omits contract: $($entry[0]): $token"
        }
    }
}

$coverageTileCommonPath = Join-Path $root 'tools\coverage-tile-differential-common.ps1'
if (-not (Test-Path -LiteralPath $coverageTileCommonPath -PathType Leaf)) {
    throw 'COVERAGE_TILE_DIFFERENTIAL_COMMON_SOURCE_MISSING'
}
$coverageTileCommon = Get-Content -LiteralPath $coverageTileCommonPath -Raw -Encoding UTF8
foreach ($token in @(
        'Invoke-DifferentialGeotiffComparison', 'Invoke-DifferentialImageComparison',
        'Invoke-DifferentialSemanticComparison', 'numeric_tolerance',
        'wcs-getcoverage-raster-geotiff', 'wcs-getcoverage-red-range-subset-geotiff',
        'wmts-gettile-raster-world-png', 'limit-wmts-matrix-level',
        'wmts-rest-gettile-raster-world-png', 'wmts-rest-gettile-arc-world-png')) {
    if (-not $coverageTileCommon.Contains($token, [StringComparison]::Ordinal)) {
        throw "coverage/tile differential common omits contract: $token"
    }
}
foreach ($entry in @(
        @('tools\test-wcs-coverages.ps1','WCS_COVERAGE_GATE=PASS','CAPTURE_COUNT=6'),
        @('tools\test-wmts-images.ps1','WMTS_IMAGE_GATE=PASS','CAPTURE_COUNT=2'),
        @('tools\test-wmts-matrix-boundary.ps1','WMTS_MATRIX_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS','CAPTURE_COUNT=1'),
        @('tools\test-wmts-rest-images.ps1','WMTS_REST_IMAGE_GATE=PASS','CAPTURE_COUNT=2'))) {
    $source = Get-Content -LiteralPath (Join-Path $root $entry[0]) -Raw -Encoding UTF8
    foreach ($token in @('COVERAGE_TILE_RESULT INDEX=', $entry[1], $entry[2])) {
        if (-not $source.Contains($token, [StringComparison]::Ordinal)) {
            throw "coverage/tile runner omits contract: $($entry[0]): $token"
        }
    }
}

$boundaryAuthCommonPath = Join-Path $root 'tools\boundary-authorization-differential-common.ps1'
if (-not (Test-Path -LiteralPath $boundaryAuthCommonPath -PathType Leaf)) {
    throw 'BOUNDARY_AUTHORIZATION_DIFFERENTIAL_COMMON_SOURCE_MISSING'
}
$boundaryAuthCommon = Get-Content -LiteralPath $boundaryAuthCommonPath -Raw -Encoding UTF8
$boundaryAuthSurface = $boundaryAuthCommon + (Get-Content -LiteralPath `
    (Join-Path $root 'tools\differential-runner-common.ps1') -Raw -Encoding UTF8)
foreach ($token in @(
        'Invoke-DifferentialSemanticComparison', 'ResponseHeadersRead',
        'GEOSERVER_RS_ALLOW_ANONYMOUS_READ',
        'boundary-wms-invalid-operation', 'boundary-wcs-getcoverage-missing-coverage',
        'auth-anonymous-wms-read', 'auth-anonymous-rest-denied',
        'limit-wms-zero-width', 'limit-wcs-duplicate-subset-axis')) {
    if (-not $boundaryAuthSurface.Contains($token, [StringComparison]::Ordinal)) {
        throw "boundary/authorization differential common omits contract: $token"
    }
}
foreach ($entry in @(
        @('tools\test-cross-service-boundary.ps1',
            'CROSS_SERVICE_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS','CAPTURE_COUNT=9'),
        @('tools\test-authorization-anonymous.ps1',
            'AUTHORIZATION_ANONYMOUS_GATE=PASS','CAPTURE_COUNT=5'),
        @('tools\test-resource-boundaries.ps1',
            'RESOURCE_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS','CAPTURE_COUNT=7'))) {
    $source = Get-Content -LiteralPath (Join-Path $root $entry[0]) -Raw -Encoding UTF8
    foreach ($token in @('BOUNDARY_AUTH_RESULT INDEX=', $entry[1], $entry[2])) {
        if (-not $source.Contains($token, [StringComparison]::Ordinal)) {
            throw "boundary/authorization runner omits contract: $($entry[0]): $token"
        }
    }
}

if ($SelfTest) {
    $output = (& (Join-Path $root 'tools\test-authenticated-role-differential.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $output -notmatch 'AUTHENTICATED_ROLE_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'authenticated role differential self-test failed'
    }
    foreach ($runnerRelative in @($matrix.cases.runner | Sort-Object -Unique)) {
        if ($runnerRelative -eq 'tools/test-authenticated-role-differential.ps1') { continue }
        $runnerPath = Join-Path $root $runnerRelative.Replace(
            '/', [IO.Path]::DirectorySeparatorChar)
        & $runnerPath -SelfTest *> $null
        if ($LASTEXITCODE -ne 0) { throw "differential runner self-test failed: $runnerRelative" }
    }
    $postgisOutput = (& (Join-Path $root 'tools\test-postgis-reference-differential.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $postgisOutput -notmatch 'POSTGIS_REFERENCE_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'PostGIS reference differential self-test failed'
    }
    $backendOutput = (& (Join-Path $root 'tools\test-backend-cancellation-differential.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $backendOutput -notmatch 'BACKEND_CANCELLATION_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'backend cancellation differential self-test failed'
    }
    $wfsSuccessOutput = (& (Join-Path $root 'tools\test-wfs-success.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $wfsSuccessOutput -notmatch 'WFS_SUCCESS_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'WFS success differential self-test failed'
    }
    $wfsBoundaryOutput = (& (Join-Path $root 'tools\test-wfs-boundary.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $wfsBoundaryOutput -notmatch 'WFS_BOUNDARY_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'WFS boundary differential self-test failed'
    }
    $wfsStoredQueryLockOutput = (& (Join-Path $root `
            'tools\test-get-feature-with-lock-stored-query-differential.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $wfsStoredQueryLockOutput -notmatch `
            'GET_FEATURE_WITH_LOCK_STORED_QUERY_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'WFS stored-query lock differential self-test failed'
    }
    $wfsSlowReaderOutput = (& (Join-Path $root 'tools\test-slow-client-recovery.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $wfsSlowReaderOutput -notmatch 'SLOW_CLIENT_HTTP_RECOVERY_SELF_TEST=PASS') {
        throw 'WFS slow-reader recovery self-test failed'
    }
    foreach ($entrypoint in @(
            'test-wms-exception-images.ps1', 'test-wms-images.ps1',
            'test-wms-colormap-legend.ps1', 'test-wms-rgb-legend.ps1')) {
        $wmsImageOutput = (& (Join-Path $root "tools\$entrypoint") -SelfTest 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or $wmsImageOutput -notmatch 'WMS_IMAGE_SELF_TEST=PASS') {
            throw "WMS image differential self-test failed: $entrypoint"
        }
    }
    foreach ($entrypoint in @(
            'test-wcs-coverages.ps1', 'test-wmts-images.ps1',
            'test-wmts-matrix-boundary.ps1', 'test-wmts-rest-images.ps1')) {
        $coverageTileOutput = (& (Join-Path $root "tools\$entrypoint") `
                -SelfTest 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $coverageTileOutput -notmatch 'COVERAGE_TILE_SELF_TEST=PASS') {
            throw "coverage/tile differential self-test failed: $entrypoint"
        }
    }
    foreach ($entrypoint in @(
            'test-cross-service-boundary.ps1', 'test-authorization-anonymous.ps1',
            'test-resource-boundaries.ps1')) {
        $boundaryAuthOutput = (& (Join-Path $root "tools\$entrypoint") `
                -SelfTest 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $boundaryAuthOutput -notmatch 'BOUNDARY_AUTH_SELF_TEST=PASS') {
            throw "boundary/authorization differential self-test failed: $entrypoint"
        }
    }
    $postgisSource = Get-Content -LiteralPath `
        (Join-Path $root 'tools\test-postgis-reference-differential.ps1') -Raw -Encoding UTF8
    foreach ($token in @(
            'ResponseHeadersRead', 'RESULTTYPE=hits', 'REFERENCE_READER_AUTHORIZATION',
            'TASTEGEO_DIFF_READER_TOKEN', 'POSTGIS_REFERENCE_RESULT INDEX=',
            'POSTGIS_REFERENCE_FEATURE_TYPE_COUNT=', 'POSTGIS_REFERENCE_STATUS_EXACT=',
            'POSTGIS_REFERENCE_CONTENT_TYPE_EXACT=', 'POSTGIS_REFERENCE_MATCHED_EXACT=',
            'POSTGIS_REFERENCE_DIFFERENTIAL_GATE=PASS')) {
        if (-not $postgisSource.Contains($token, [StringComparison]::Ordinal)) {
            throw "PostGIS reference runner omits contract: $token"
        }
    }
    $matrixOutput = (& (Join-Path $root 'tools\test-differential-matrix.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $matrixOutput -notmatch 'DIFFERENTIAL_MATRIX_SELF_TEST=PASS') {
        throw 'differential matrix self-test failed'
    }
}

Write-Output "DIFFERENTIAL_RUNNER_SOURCE_COUNT=$($required.Count)"
Write-Output 'DIFFERENTIAL_RUNNER_SOURCE_CLOSURE_GATE=PASS'
