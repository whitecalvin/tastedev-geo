. (Join-Path $PSScriptRoot 'differential-runner-common.ps1')

function Get-CoverageTileDifferentialConfiguration([string]$CaseId) {
    $wcsBase = @{ SERVICE='WCS'; REQUEST='GetCoverage'; VERSION='2.0.1';
        COVERAGEID='nurc__Img_Sample'; FORMAT='image/tiff;application=geotiff' }
    $wmtsBase = @{ SERVICE='WMTS'; REQUEST='GetTile'; VERSION='1.0.0';
        STYLE='raster'; FORMAT='image/png'; TILEMATRIXSET='EPSG:900913';
        TILEMATRIX='EPSG:900913:0'; TILEROW='0'; TILECOL='0' }
    switch ($CaseId) {
        'DIFF-002' {
            $full=$wcsBase.Clone()
            $scaled=$wcsBase.Clone(); $scaled.SCALEFACTOR='0.5'
            $projected=$wcsBase.Clone(); $projected.OUTPUTCRS='EPSG:3857'
            $scalar=$wcsBase.Clone(); $scalar.COVERAGEID='nurc__Arc_Sample'
            $range=$wcsBase.Clone(); $range.RANGESUBSET='Red band'
            return [pscustomobject]@{ Count=6; Kind='geotiff'; ExpectedStatus=200;
                ExpectedMedia='image/tiff'; numeric_tolerance=0.000000001; Cases=@(
                    [pscustomobject]@{ Id='wcs-getcoverage-raster-geotiff'; Path='wcs'; Query=$full },
                    [pscustomobject]@{ Id='wcs-getcoverage-raster-subset-geotiff'; Path='wcs';
                        RawQuery='SERVICE=WCS&REQUEST=GetCoverage&VERSION=2.0.1&COVERAGEID=nurc__Img_Sample&FORMAT=image%2Ftiff%3Bapplication%3Dgeotiff&SUBSET=Long%28-120%2C-100%29&SUBSET=Lat%2830%2C45%29' },
                    [pscustomobject]@{ Id='wcs-getcoverage-raster-scaled-geotiff'; Path='wcs'; Query=$scaled },
                    [pscustomobject]@{ Id='wcs-getcoverage-raster-output-3857-geotiff'; Path='wcs'; Query=$projected },
                    [pscustomobject]@{ Id='wcs-getcoverage-scalar-geotiff'; Path='wcs'; Query=$scalar },
                    [pscustomobject]@{ Id='wcs-getcoverage-red-range-subset-geotiff'; Path='wcs'; Query=$range }) }
        }
        'DIFF-003' {
            $raster=$wmtsBase.Clone(); $raster.LAYER='nurc:Img_Sample'
            $arc=$wmtsBase.Clone(); $arc.LAYER='nurc:Arc_Sample'; $arc.STYLE='rain'
            return [pscustomobject]@{ Count=2; Kind='image'; ExpectedStatus=200;
                ExpectedMedia='image/png'; max_changed_fraction=0.90;
                max_mean_absolute_error=2.0; min_ssim=0.97; Cases=@(
                    [pscustomobject]@{ Id='wmts-gettile-raster-world-png';
                        Path='gwc/service/wmts'; Query=$raster },
                    [pscustomobject]@{ Id='wmts-gettile-arc-world-png';
                        Path='gwc/service/wmts'; Query=$arc }) }
        }
        'DIFF-014' {
            $boundary=$wmtsBase.Clone(); $boundary.LAYER='nurc:Img_Sample';
            $boundary.TILEMATRIX='EPSG:900913:25'
            return [pscustomobject]@{ Count=1; Kind='ogc-exception'; ExpectedStatus=400;
                ExpectedMedia='text/xml'; Cases=@(
                    [pscustomobject]@{ Id='limit-wmts-matrix-level';
                        Path='gwc/service/wmts'; Query=$boundary }) }
        }
        'DIFF-017' {
            return [pscustomobject]@{ Count=2; Kind='image'; ExpectedStatus=200;
                ExpectedMedia='image/png'; max_changed_fraction=0.90;
                max_mean_absolute_error=2.0; min_ssim=0.97; Cases=@(
                    [pscustomobject]@{ Id='wmts-rest-gettile-raster-world-png';
                        Path='gwc/service/wmts/rest/nurc:Img_Sample/raster/EPSG:900913/EPSG:900913:0/0/0';
                        Query=@{ format='image/png' } },
                    [pscustomobject]@{ Id='wmts-rest-gettile-arc-world-png';
                        Path='gwc/service/wmts/rest/nurc:Arc_Sample/rain/EPSG:900913/EPSG:900913:0/0/0';
                        Query=@{ format='image/png' } }) }
        }
        default { throw 'COVERAGE_TILE_CASE_ID_INVALID' }
    }
}

function Test-CoverageTileDifferentialDecision([object[]]$Results, [int]$ExpectedCount) {
    return $Results.Count -eq $ExpectedCount -and @($Results | Where-Object {
                -not $_.ReferenceExpected -or -not $_.CandidateExpected -or
                -not $_.MediaExact -or -not $_.BodyExact
            }).Count -eq 0
}

function Invoke-CoverageTileDifferentialSelfTest([string]$CaseId) {
    $configuration=Get-CoverageTileDifferentialConfiguration $CaseId
    $pass=@(1..$configuration.Count | ForEach-Object { [pscustomobject]@{
                ReferenceExpected=$true; CandidateExpected=$true;
                MediaExact=$true; BodyExact=$true } })
    $fail=@($pass | ForEach-Object { $_.PSObject.Copy() }); $fail[-1].BodyExact=$false
    if (@($configuration.Cases).Count -ne $configuration.Count -or
        @($configuration.Cases.Id | Sort-Object -Unique).Count -ne $configuration.Count -or
        -not (Test-CoverageTileDifferentialDecision $pass $configuration.Count) -or
        (Test-CoverageTileDifferentialDecision $fail $configuration.Count)) {
        throw 'COVERAGE_TILE_SELF_TEST_FAILED'
    }
    Write-Output 'COVERAGE_TILE_SELF_TEST=PASS'
}

function Invoke-CoverageTileBodyComparison(
    [pscustomobject]$Configuration,
    [byte[]]$ReferenceBody,
    [byte[]]$CandidateBody,
    [string]$TemporaryDirectory
) {
    switch ($Configuration.Kind) {
        'geotiff' {
            return Invoke-DifferentialGeotiffComparison $ReferenceBody $CandidateBody `
                $TemporaryDirectory $Configuration.numeric_tolerance
        }
        'image' {
            return Invoke-DifferentialImageComparison $ReferenceBody $CandidateBody `
                $TemporaryDirectory $Configuration.max_changed_fraction `
                $Configuration.max_mean_absolute_error $Configuration.min_ssim
        }
        'ogc-exception' {
            return Invoke-DifferentialSemanticComparison 'ogc-exception' $ReferenceBody `
                $CandidateBody $TemporaryDirectory
        }
        default { throw 'COVERAGE_TILE_COMPARISON_KIND_INVALID' }
    }
}

function Invoke-CoverageTileDifferential(
    [string]$CaseId,
    [string]$EnvFile,
    [string]$CandidateBinaryPath,
    [int]$StartupTimeoutSeconds,
    [bool]$RequireReleaseEvidence,
    [string]$ResultMarker,
    [string]$CountMarker,
    [string]$PassMarker
) {
    if ($ResultMarker -cne 'COVERAGE_TILE_RESULT INDEX=' -or
        $CountMarker -notmatch '^CAPTURE_COUNT=(?:1|2|6)$' -or
        $PassMarker -notin @('WCS_COVERAGE_GATE=PASS','WMTS_IMAGE_GATE=PASS',
            'WMTS_MATRIX_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS','WMTS_REST_IMAGE_GATE=PASS')) {
        throw 'COVERAGE_TILE_OUTPUT_CONTRACT_INVALID'
    }
    $configuration=Get-CoverageTileDifferentialConfiguration $CaseId
    if ($CountMarker -cne "CAPTURE_COUNT=$($configuration.Count)") {
        throw 'COVERAGE_TILE_COUNT_CONTRACT_INVALID'
    }
    $settings=Get-DifferentialSettings $EnvFile @(
        'REFERENCE_URL','REFERENCE_READER_AUTHORIZATION','TASTEGEO_DIFF_READER_TOKEN',
        'GEOSERVER_DATA_DIR','POSTGIS_URL')
    if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
        $CandidateBinaryPath=[Environment]::GetEnvironmentVariable(
            'TASTEGEO_DIFF_CANDIDATE_BINARY','Process')
    }
    if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
        throw 'CANDIDATE_BINARY_UNAVAILABLE'
    }
    $candidateBinary=(Resolve-Path -LiteralPath $CandidateBinaryPath).Path
    Assert-DifferentialReleaseBinding $candidateBinary $RequireReleaseEvidence
    $referenceUri=Get-DifferentialReferenceUri ([string]$settings.REFERENCE_URL)
    $candidate=$null; $client=$null
    try {
        $candidate=Start-DifferentialCandidate $candidateBinary $settings $StartupTimeoutSeconds
        $client=New-DifferentialHttpClient 60
        $results=[Collections.Generic.List[object]]::new()
        for($index=0; $index -lt $configuration.Cases.Count; $index++) {
            $case=$configuration.Cases[$index]
            $query=if($case.RawQuery){[string]$case.RawQuery}else{ConvertTo-DifferentialQuery $case.Query}
            $path="$($case.Path)?$query"
            try {
                $reference=Invoke-DifferentialRequest $client $referenceUri $path `
                    ([string]$settings.REFERENCE_READER_AUTHORIZATION)
            } catch { throw 'REFERENCE_COVERAGE_TILE_REQUEST_FAILED' }
            try {
                $candidateResponse=Invoke-DifferentialRequest $client $candidate.Uri $path `
                    ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)")
            } catch { throw 'CANDIDATE_COVERAGE_TILE_REQUEST_FAILED' }
            $result=[pscustomobject]@{
                ReferenceExpected=$reference.Status -eq $configuration.ExpectedStatus -and
                    $reference.MediaType -ceq $configuration.ExpectedMedia
                CandidateExpected=$candidateResponse.Status -eq $configuration.ExpectedStatus -and
                    $candidateResponse.MediaType -ceq $configuration.ExpectedMedia
                MediaExact=$reference.MediaType -ceq $candidateResponse.MediaType
                BodyExact=Invoke-CoverageTileBodyComparison $configuration $reference.Body `
                    $candidateResponse.Body $candidate.Temporary
            }
            $results.Add($result)
            Write-Output (("{0}{1:000} ID={2} REFERENCE_EXPECTED={3} " +
                "CANDIDATE_EXPECTED={4} MEDIA_EXACT={5} BODY_EXACT={6}") -f
                $ResultMarker,($index+1),$case.Id,
                $result.ReferenceExpected.ToString().ToLowerInvariant(),
                $result.CandidateExpected.ToString().ToLowerInvariant(),
                $result.MediaExact.ToString().ToLowerInvariant(),
                $result.BodyExact.ToString().ToLowerInvariant())
        }
        Write-Output $CountMarker
        if (-not (Test-CoverageTileDifferentialDecision @($results) $configuration.Count)) {
            Write-Output ($PassMarker.Replace('=PASS','=FAIL'))
            throw 'COVERAGE_TILE_DIFFERENTIAL_FAILED'
        }
        Write-Output $PassMarker
    } finally {
        if($client){$client.Dispose()}
        Stop-DifferentialCandidate $candidate
    }
}
