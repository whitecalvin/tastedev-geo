$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

. (Join-Path $PSScriptRoot 'ogc-cite-preflight-diagnostics.ps1')

$testRoot = Join-Path ([IO.Path]::GetTempPath()) (
    'tastegeo-preflight-diagnostics-' + [Guid]::NewGuid().ToString('N')
)
[IO.Directory]::CreateDirectory($testRoot) | Out-Null
try {
    $password = 'diagnostic-password-value'
    $reader = 'diagnostic-reader-token'
    $admin = 'diagnostic-admin-token'
    $connection = "postgresql://cite:$password@127.0.0.1:5432/cite_wfs20"
    $stdout = "candidate starting`nAuthorization: Bearer $reader`n$connection`n"
    $stderr = "password=$password admin=Bearer $admin`nstartup failed`n"

    Write-OgcCiteProcessDiagnostics -OutputDirectory $testRoot `
        -StandardOutput $stdout -StandardError $stderr -ExitCode 17 `
        -TerminationReason preflight-failed `
        -Secrets @($password, $reader, $admin, $connection)

    $stdoutPath = Join-Path $testRoot 'preflight-candidate.stdout.log'
    $stderrPath = Join-Path $testRoot 'preflight-candidate.stderr.log'
    $metadataPath = Join-Path $testRoot 'preflight-candidate-exit.json'
    foreach ($path in @($stdoutPath, $stderrPath, $metadataPath)) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw 'preflight diagnostic expected output is missing'
        }
    }
    $persisted = (Get-Content -LiteralPath $stdoutPath -Raw) +
        (Get-Content -LiteralPath $stderrPath -Raw) +
        (Get-Content -LiteralPath $metadataPath -Raw)
    foreach ($secret in @($password, $reader, $admin, $connection)) {
        if ($persisted.Contains($secret, [StringComparison]::Ordinal)) {
            throw 'preflight diagnostic persisted a secret'
        }
    }
    $authorizationLines = @($persisted -split "`n" | Where-Object {
            $_ -match '(?i)^\s*authorization\s*[:=]'
        })
    if ($persisted -match '(?i)postgresql://(?!\[REDACTED\]@)[^\s]+@' -or
        $persisted -match '(?i)bearer\s+(?!\[REDACTED\])\S+' -or
        @($authorizationLines | Where-Object {
                $_ -notmatch '(?i)^\s*authorization\s*[:=]\s*\[REDACTED\]\s*$'
            }).Count -ne 0) {
        throw 'preflight diagnostic persisted a credential pattern'
    }
    $metadata = Get-Content -LiteralPath $metadataPath -Raw | ConvertFrom-Json
    if ([int]$metadata.exit_code -ne 17 -or
        [string]$metadata.termination_reason -cne 'preflight-failed' -or
        [string]$metadata.redaction -cne 'applied') {
        throw 'preflight diagnostic metadata is invalid'
    }

    $overwriteRejected = $false
    try {
        Write-OgcCiteProcessDiagnostics -OutputDirectory $testRoot `
            -StandardOutput '' -StandardError '' -ExitCode 0 `
            -TerminationReason preflight-complete
    } catch {
        $overwriteRejected = $true
    }
    if (-not $overwriteRejected) {
        throw 'preflight diagnostic overwrite was not rejected'
    }

    $httpRoot = Join-Path $testRoot 'http'
    [IO.Directory]::CreateDirectory($httpRoot) | Out-Null
    $httpBody = '<?xml version="1.0"?><ows:ExceptionReport xmlns:ows="http://www.opengis.net/ows/1.1"><ows:Exception exceptionCode="InvalidValue"/></ows:ExceptionReport>'
    Write-OgcCiteHttpObservation -OutputDirectory $httpRoot `
        -Label 'invalid-feature-insert' -StatusCode 400 -Content $httpBody
    $httpPath = Join-Path $httpRoot 'invalid-feature-insert-http-observation.json'
    $http = Get-Content -LiteralPath $httpPath -Raw | ConvertFrom-Json
    if ([int]$http.status_code -ne 400 -or
        [string]$http.exception_code -cne 'InvalidValue' -or
        [bool]$http.body_persisted -or
        [int]$http.body_bytes -le 0 -or
        [string]$http.body_sha256 -notmatch '^sha256:[0-9a-f]{64}$') {
        throw 'preflight HTTP observation metadata is invalid'
    }
    if ((Get-Content -LiteralPath $httpPath -Raw).Contains(
            'ExceptionReport', [StringComparison]::Ordinal)) {
        throw 'preflight HTTP observation persisted response content'
    }

    $successRoot = Join-Path $testRoot 'success'
    [IO.Directory]::CreateDirectory($successRoot) | Out-Null
    Write-OgcCiteProcessDiagnostics -OutputDirectory $successRoot `
        -StandardOutput 'ready' -StandardError '' -ExitCode 0 `
        -TerminationReason preflight-complete
    $successMetadata = Get-Content -LiteralPath (
        Join-Path $successRoot 'preflight-candidate-exit.json'
    ) -Raw | ConvertFrom-Json
    if ([int]$successMetadata.exit_code -ne 0 -or
        [string]$successMetadata.termination_reason -cne 'preflight-complete') {
        throw 'preflight success diagnostic metadata is invalid'
    }

    $preflightSource = Get-Content -LiteralPath (
        Join-Path $PSScriptRoot 'test-ogc-cite-authenticated-candidate-preflight.ps1'
    ) -Raw
    $captureIndex = $preflightSource.IndexOf(
        'Write-OgcCiteProcessDiagnostics', [StringComparison]::Ordinal
    )
    $disposeIndex = $preflightSource.IndexOf(
        '$candidate.Dispose()', [StringComparison]::Ordinal
    )
    if ($captureIndex -lt 0 -or $disposeIndex -lt 0 -or $captureIndex -ge $disposeIndex -or
        -not $preflightSource.Contains(
            '-Secrets @($connection, $databasePassword, $readerToken, $adminToken)',
            [StringComparison]::Ordinal
        )) {
        throw 'authenticated preflight diagnostic integration is invalid'
    }

    Write-Output 'OGC_CITE_PREFLIGHT_DIAGNOSTIC_REDACTION=PASS'
    Write-Output 'OGC_CITE_PREFLIGHT_DIAGNOSTIC_EXIT_CODE=PASS'
    Write-Output 'OGC_CITE_PREFLIGHT_DIAGNOSTIC_CREATE_NEW=PASS'
    Write-Output 'OGC_CITE_PREFLIGHT_HTTP_OBSERVATION=PASS'
    Write-Output 'OGC_CITE_PREFLIGHT_DIAGNOSTIC_SUCCESS_PATH=PASS'
    Write-Output 'OGC_CITE_PREFLIGHT_DIAGNOSTIC_INTEGRATION=PASS'
} finally {
    $resolved = [IO.Path]::GetFullPath($testRoot)
    $tempPrefix = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    if ($resolved.StartsWith($tempPrefix, [StringComparison]::OrdinalIgnoreCase) -and
        (Split-Path -Leaf $resolved).StartsWith('tastegeo-preflight-diagnostics-',
            [StringComparison]::Ordinal)) {
        Remove-Item -LiteralPath $resolved -Recurse -Force -ErrorAction SilentlyContinue
    }
}
