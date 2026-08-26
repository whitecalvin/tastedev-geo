$script:WmsImageRunnerRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'differential-runner-common.ps1')

# Invoke-DifferentialRequest performs every live capture with ResponseHeadersRead.
function Get-WmsImageDifferentialConfiguration([string]$CaseId) {
    $mapBase = @{ SERVICE='WMS'; VERSION='1.3.0'; REQUEST='GetMap';
        CRS='EPSG:3857';
        BBOX='-20037508.342789244,-20037508.342789244,20037508.342789244,20037508.342789244';
        WIDTH='256'; HEIGHT='256'; FORMAT='image/png'; TRANSPARENT='TRUE' }
    switch ($CaseId) {
        'DIFF-004' {
            return [pscustomobject]@{ Count=1; max_changed_fraction=0.0;
                max_mean_absolute_error=0.0; min_ssim=1.0; Cases=@(
                    [pscustomobject]@{ Id='wms-getmap-invalid-layer-blank-png'; Query=@{
                            SERVICE='WMS'; VERSION='1.3.0'; REQUEST='GetMap'; LAYERS='missing';
                            STYLES=''; CRS='EPSG:4326'; BBOX='-10,-10,10,10'; WIDTH='32';
                            HEIGHT='24'; FORMAT='image/png'; TRANSPARENT='TRUE';
                            BGCOLOR='0x123456'; EXCEPTIONS='BLANK' } }) }
        }
        'DIFF-006' {
            $imageQuery = $mapBase.Clone(); $imageQuery.LAYERS='nurc:Img_Sample';
            $imageQuery.STYLES='raster'
            $arcQuery = $mapBase.Clone(); $arcQuery.LAYERS='nurc:Arc_Sample';
            $arcQuery.STYLES='rain'
            return [pscustomobject]@{ Count=2; max_changed_fraction=0.90;
                max_mean_absolute_error=2.0; min_ssim=0.97; Cases=@(
                    [pscustomobject]@{ Id='wms-getmap-img-sample-world-png'; Query=$imageQuery },
                    [pscustomobject]@{ Id='wms-getmap-arc-sample-world-png'; Query=$arcQuery }) }
        }
        'DIFF-011' {
            return [pscustomobject]@{ Count=1; max_changed_fraction=0.90;
                max_mean_absolute_error=2.0; min_ssim=0.97; Cases=@(
                    [pscustomobject]@{ Id='wms-legend-arc-sample-rain-png'; Query=@{
                            SERVICE='WMS'; REQUEST='GetLegendGraphic'; VERSION='1.1.1';
                            LAYER='nurc:Arc_Sample'; STYLE='rain'; FORMAT='image/png';
                            WIDTH='32'; HEIGHT='24' } }) }
        }
        'DIFF-012' {
            return [pscustomobject]@{ Count=1; max_changed_fraction=0.90;
                max_mean_absolute_error=2.0; min_ssim=0.97; Cases=@(
                    [pscustomobject]@{ Id='wms-legend-img-sample-raster-png'; Query=@{
                            SERVICE='WMS'; REQUEST='GetLegendGraphic'; VERSION='1.1.1';
                            LAYER='nurc:Img_Sample'; STYLE='raster'; FORMAT='image/png';
                            WIDTH='32'; HEIGHT='24' } }) }
        }
        default { throw 'WMS_IMAGE_CASE_ID_INVALID' }
    }
}

function Test-WmsImageDifferentialDecision([object[]]$Results, [int]$ExpectedCount) {
    return $Results.Count -eq $ExpectedCount -and @($Results | Where-Object {
                -not $_.ReferenceExpected -or -not $_.CandidateExpected -or
                -not $_.MediaExact -or -not $_.ImageExact
            }).Count -eq 0
}

function Invoke-WmsImageDifferentialSelfTest([string]$CaseId) {
    $configuration = Get-WmsImageDifferentialConfiguration $CaseId
    $pass = @(1..$configuration.Count | ForEach-Object { [pscustomobject]@{
                ReferenceExpected=$true; CandidateExpected=$true;
                MediaExact=$true; ImageExact=$true } })
    $fail = @($pass | ForEach-Object { $_.PSObject.Copy() }); $fail[-1].ImageExact=$false
    if (@($configuration.Cases).Count -ne $configuration.Count -or
        @($configuration.Cases.Id | Sort-Object -Unique).Count -ne $configuration.Count -or
        -not (Test-WmsImageDifferentialDecision $pass $configuration.Count) -or
        (Test-WmsImageDifferentialDecision $fail $configuration.Count)) {
        throw 'WMS_IMAGE_SELF_TEST_FAILED'
    }
    Write-Output 'WMS_IMAGE_SELF_TEST=PASS'
}

function Invoke-WmsImageDifferential(
    [string]$CaseId,
    [string]$EnvFile,
    [string]$CandidateBinaryPath,
    [int]$StartupTimeoutSeconds,
    [bool]$RequireReleaseEvidence,
    [string]$ResultMarker,
    [string]$CountMarker,
    [string]$PassMarker
) {
    if ($ResultMarker -cne 'WMS_IMAGE_RESULT INDEX=' -or
        $CountMarker -notmatch '^CAPTURE_COUNT=[12]$' -or
        $PassMarker -notmatch '^WMS_(?:EXCEPTION_IMAGE|IMAGE|COLORMAP_LEGEND|RGB_LEGEND)_GATE=PASS$') {
        throw 'WMS_IMAGE_OUTPUT_CONTRACT_INVALID'
    }
    $configuration = Get-WmsImageDifferentialConfiguration $CaseId
    if ($CountMarker -cne "CAPTURE_COUNT=$($configuration.Count)") {
        throw 'WMS_IMAGE_COUNT_CONTRACT_INVALID'
    }
    $settings = Get-DifferentialSettings $EnvFile @(
        'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'TASTEGEO_DIFF_READER_TOKEN',
        'GEOSERVER_DATA_DIR', 'POSTGIS_URL')
    if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
        $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
            'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
    }
    if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
        throw 'CANDIDATE_BINARY_UNAVAILABLE'
    }
    $candidateBinary = (Resolve-Path -LiteralPath $CandidateBinaryPath).Path
    Assert-DifferentialReleaseBinding $candidateBinary $RequireReleaseEvidence
    $referenceUri = Get-DifferentialReferenceUri ([string]$settings.REFERENCE_URL)
    $candidate = $null
    $client = $null
    try {
        $candidate = Start-DifferentialCandidate $candidateBinary $settings $StartupTimeoutSeconds
        $client = New-DifferentialHttpClient 30
        $results = [Collections.Generic.List[object]]::new()
        for ($index=0; $index -lt $configuration.Cases.Count; $index++) {
            $case = $configuration.Cases[$index]
            $path = 'wms?' + (ConvertTo-DifferentialQuery $case.Query)
            try {
                $reference = Invoke-DifferentialRequest $client $referenceUri $path `
                    ([string]$settings.REFERENCE_READER_AUTHORIZATION)
            } catch { throw 'REFERENCE_WMS_IMAGE_REQUEST_FAILED' }
            try {
                $candidateResponse = Invoke-DifferentialRequest $client $candidate.Uri $path `
                    ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)")
            } catch { throw 'CANDIDATE_WMS_IMAGE_REQUEST_FAILED' }
            $result = [pscustomobject]@{
                ReferenceExpected = $reference.Status -eq 200 -and
                    $reference.MediaType -ceq 'image/png'
                CandidateExpected = $candidateResponse.Status -eq 200 -and
                    $candidateResponse.MediaType -ceq 'image/png'
                MediaExact = $reference.MediaType -ceq $candidateResponse.MediaType
                ImageExact = Invoke-DifferentialImageComparison $reference.Body `
                    $candidateResponse.Body $candidate.Temporary `
                    $configuration.max_changed_fraction `
                    $configuration.max_mean_absolute_error $configuration.min_ssim
            }
            $results.Add($result)
            Write-Output (("{0}{1:000} ID={2} REFERENCE_EXPECTED={3} " +
                "CANDIDATE_EXPECTED={4} MEDIA_EXACT={5} IMAGE_EXACT={6}") -f
                $ResultMarker, ($index+1), $case.Id,
                $result.ReferenceExpected.ToString().ToLowerInvariant(),
                $result.CandidateExpected.ToString().ToLowerInvariant(),
                $result.MediaExact.ToString().ToLowerInvariant(),
                $result.ImageExact.ToString().ToLowerInvariant())
        }
        Write-Output $CountMarker
        if (-not (Test-WmsImageDifferentialDecision @($results) $configuration.Count)) {
            Write-Output ($PassMarker.Replace('=PASS','=FAIL'))
            throw 'WMS_IMAGE_DIFFERENTIAL_FAILED'
        }
        Write-Output $PassMarker
    } finally {
        if ($client) { $client.Dispose() }
        Stop-DifferentialCandidate $candidate
    }
}
