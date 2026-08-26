. (Join-Path $PSScriptRoot 'differential-runner-common.ps1')

function Get-BoundaryAuthorizationConfiguration([string]$CaseId) {
    switch ($CaseId) {
        'DIFF-007' {
            return [pscustomobject]@{ Count=9; Mode='semantic'; Cases=@(
                [pscustomobject]@{ Id='boundary-wms-invalid-operation'; Path='wms'; Query=@{ SERVICE='WMS'; REQUEST='NotAnOperation'; VERSION='1.3.0' } },
                [pscustomobject]@{ Id='boundary-wms-getmap-missing-parameters'; Path='wms'; Query=@{ SERVICE='WMS'; REQUEST='GetMap'; VERSION='1.3.0' } },
                [pscustomobject]@{ Id='boundary-wms-featureinfo-missing-context'; Path='wms'; Query=@{ SERVICE='WMS'; REQUEST='GetFeatureInfo'; VERSION='1.3.0' } },
                [pscustomobject]@{ Id='boundary-wmts-gettile-missing-layer'; Path='gwc/service/wmts'; Query=@{ SERVICE='WMTS'; REQUEST='GetTile'; VERSION='1.0.0' } },
                [pscustomobject]@{ Id='boundary-wmts-unknown-layer'; Path='gwc/service/wmts'; Query=@{ SERVICE='WMTS'; REQUEST='GetTile'; VERSION='1.0.0'; LAYER='missing:unknown'; STYLE=''; FORMAT='image/png'; TILEMATRIXSET='EPSG:3857'; TILEMATRIX='EPSG:3857:0'; TILEROW='0'; TILECOL='0' } },
                [pscustomobject]@{ Id='boundary-wmts-invalid-operation'; Path='gwc/service/wmts'; Query=@{ SERVICE='WMTS'; REQUEST='NotAnOperation'; VERSION='1.0.0' } },
                [pscustomobject]@{ Id='boundary-wcs-describe-missing-coverage'; Path='wcs'; Query=@{ SERVICE='WCS'; REQUEST='DescribeCoverage'; VERSION='2.0.1' } },
                [pscustomobject]@{ Id='boundary-wcs-describe-unknown-coverage'; Path='wcs'; Query=@{ SERVICE='WCS'; REQUEST='DescribeCoverage'; VERSION='2.0.1'; COVERAGEID='missing__unknown' } },
                [pscustomobject]@{ Id='boundary-wcs-getcoverage-missing-coverage'; Path='wcs'; Query=@{ SERVICE='WCS'; REQUEST='GetCoverage'; VERSION='2.0.1' } }) }
        }
        'DIFF-008' {
            return [pscustomobject]@{ Count=5; Mode='authorization'; Cases=@(
                [pscustomobject]@{ Id='auth-anonymous-wms-read'; Path='wms'; Decision='allow'; Query=@{ SERVICE='WMS'; REQUEST='GetCapabilities'; VERSION='1.3.0' } },
                [pscustomobject]@{ Id='auth-anonymous-wfs-read'; Path='wfs'; Decision='allow'; Query=@{ SERVICE='WFS'; REQUEST='GetCapabilities'; VERSION='2.0.0' } },
                [pscustomobject]@{ Id='auth-anonymous-wmts-read'; Path='gwc/service/wmts'; Decision='allow'; Query=@{ SERVICE='WMTS'; REQUEST='GetCapabilities'; VERSION='1.0.0' } },
                [pscustomobject]@{ Id='auth-anonymous-wcs-read'; Path='wcs'; Decision='allow'; Query=@{ SERVICE='WCS'; REQUEST='GetCapabilities'; VERSION='2.0.1' } },
                [pscustomobject]@{ Id='auth-anonymous-rest-denied'; Path='rest/workspaces.json'; Decision='deny'; Query=@{} }) }
        }
        'DIFF-010' {
            return [pscustomobject]@{ Count=7; Mode='semantic'; Cases=@(
                [pscustomobject]@{ Id='limit-wms-zero-width'; Path='wms'; Query=@{ SERVICE='WMS'; REQUEST='GetMap'; VERSION='1.3.0'; LAYERS='nurc:Img_Sample'; STYLES='raster'; CRS='EPSG:3857'; BBOX='-20037508,-20037508,20037508,20037508'; WIDTH='0'; HEIGHT='256'; FORMAT='image/png' } },
                [pscustomobject]@{ Id='limit-wms-excessive-pixels'; Path='wms'; Query=@{ SERVICE='WMS'; REQUEST='GetMap'; VERSION='1.3.0'; LAYERS='nurc:Img_Sample'; STYLES='raster'; CRS='EPSG:3857'; BBOX='-20037508,-20037508,20037508,20037508'; WIDTH='100000'; HEIGHT='100000'; FORMAT='image/png' } },
                [pscustomobject]@{ Id='limit-wfs-negative-count'; Path='wfs'; BodyKind='xml'; Query=@{ SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads'; COUNT='-1' } },
                [pscustomobject]@{ Id='limit-wfs-negative-start-index'; Path='wfs'; BodyKind='xml'; Query=@{ SERVICE='WFS'; REQUEST='GetFeature'; VERSION='2.0.0'; TYPENAMES='sf:roads'; STARTINDEX='-1' } },
                [pscustomobject]@{ Id='limit-wmts-row-out-of-range'; Path='gwc/service/wmts'; Query=@{ SERVICE='WMTS'; REQUEST='GetTile'; VERSION='1.0.0'; LAYER='nurc:Img_Sample'; STYLE='raster'; FORMAT='image/png'; TILEMATRIXSET='EPSG:900913'; TILEMATRIX='EPSG:900913:0'; TILEROW='1'; TILECOL='0' } },
                [pscustomobject]@{ Id='limit-wcs-zero-scale'; Path='wcs'; Query=@{ SERVICE='WCS'; REQUEST='GetCoverage'; VERSION='2.0.1'; COVERAGEID='nurc__Img_Sample'; FORMAT='image/tiff;application=geotiff'; SCALEFACTOR='0' } },
                [pscustomobject]@{ Id='limit-wcs-duplicate-subset-axis'; Path='wcs'; RawQuery='SERVICE=WCS&REQUEST=GetCoverage&VERSION=2.0.1&COVERAGEID=nurc__Img_Sample&FORMAT=image%2Ftiff%3Bapplication%3Dgeotiff&SUBSET=Long%28-120%2C-100%29&SUBSET=Long%28-110%2C-90%29' }) }
        }
        default { throw 'BOUNDARY_AUTHORIZATION_CASE_ID_INVALID' }
    }
}

function Test-BoundaryAuthorizationDecision([object[]]$Results, [int]$ExpectedCount) {
    return $Results.Count -eq $ExpectedCount -and @($Results | Where-Object {
                -not $_.StatusExact -or -not $_.MediaExact -or
                -not $_.BodyExact -or -not $_.DecisionExpected
            }).Count -eq 0
}

function Invoke-BoundaryAuthorizationSelfTest([string]$CaseId) {
    $configuration = Get-BoundaryAuthorizationConfiguration $CaseId
    $pass = @(1..$configuration.Count | ForEach-Object { [pscustomobject]@{
                StatusExact=$true; MediaExact=$true; BodyExact=$true; DecisionExpected=$true } })
    $fail = @($pass | ForEach-Object { $_.PSObject.Copy() }); $fail[-1].MediaExact=$false
    if (@($configuration.Cases).Count -ne $configuration.Count -or
        @($configuration.Cases.Id | Sort-Object -Unique).Count -ne $configuration.Count -or
        -not (Test-BoundaryAuthorizationDecision $pass $configuration.Count) -or
        (Test-BoundaryAuthorizationDecision $fail $configuration.Count)) {
        throw 'BOUNDARY_AUTH_SELF_TEST_FAILED'
    }
    Write-Output 'BOUNDARY_AUTH_SELF_TEST=PASS'
}

function Invoke-BoundaryAuthorizationDifferential(
    [string]$CaseId, [string]$EnvFile, [string]$CandidateBinaryPath,
    [int]$StartupTimeoutSeconds, [bool]$RequireReleaseEvidence,
    [string]$ResultMarker, [string]$CountMarker, [string]$PassMarker
) {
    $configuration = Get-BoundaryAuthorizationConfiguration $CaseId
    $settings = Get-DifferentialSettings $EnvFile @(
        'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'TASTEGEO_DIFF_READER_TOKEN',
        'GEOSERVER_DATA_DIR', 'POSTGIS_URL')
    if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
        $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
            'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
    }
    if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) { throw 'CANDIDATE_BINARY_UNAVAILABLE' }
    $candidateBinary = (Resolve-Path -LiteralPath $CandidateBinaryPath).Path
    Assert-DifferentialReleaseBinding $candidateBinary $RequireReleaseEvidence
    $referenceUri = Get-DifferentialReferenceUri ([string]$settings.REFERENCE_URL)
    $candidate = $null; $client = $null
    try {
        $extra = if ($configuration.Mode -ceq 'authorization') {
            @{ GEOSERVER_RS_ALLOW_ANONYMOUS_READ='true' }
        } else { @{} }
        $candidate = Start-DifferentialCandidate $candidateBinary $settings `
            $StartupTimeoutSeconds $extra
        $client = New-DifferentialHttpClient 60
        $results = [Collections.Generic.List[object]]::new()
        for ($index=0; $index -lt $configuration.Count; $index++) {
            $case = $configuration.Cases[$index]
            $query = if ($case.PSObject.Properties.Name -contains 'RawQuery') {
                [string]$case.RawQuery
            } else { ConvertTo-DifferentialQuery $case.Query }
            $path = [string]$case.Path
            if (-not [string]::IsNullOrEmpty($query)) { $path += '?' + $query }
            $referenceAuthorization = if ($configuration.Mode -ceq 'authorization') { '' } else { [string]$settings.REFERENCE_READER_AUTHORIZATION }
            $candidateAuthorization = if ($configuration.Mode -ceq 'authorization') { '' } else { "Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)" }
            $reference = Invoke-DifferentialRequest $client $referenceUri $path $referenceAuthorization
            $candidateResponse = Invoke-DifferentialRequest $client $candidate.Uri $path $candidateAuthorization
            $statusExact = $reference.Status -eq $candidateResponse.Status
            $mediaExact = $reference.MediaType -ceq $candidateResponse.MediaType
            $bodyExact = if ($configuration.Mode -ceq 'semantic') {
                $bodyKind = if ($case.PSObject.Properties.Name -contains 'BodyKind') {
                    [string]$case.BodyKind
                } else { 'ogc-exception' }
                Invoke-DifferentialSemanticComparison $bodyKind $reference.Body `
                    $candidateResponse.Body $candidate.Temporary
            } else { $true }
            $decisionExpected = if ($configuration.Mode -ceq 'authorization') {
                if ($case.Decision -ceq 'allow') {
                    $reference.Status -ge 200 -and $reference.Status -lt 300 -and $candidateResponse.Status -ge 200 -and $candidateResponse.Status -lt 300
                } else { $reference.Status -eq 401 -and $candidateResponse.Status -eq 401 }
            } else { $true }
            $result = [pscustomobject]@{ StatusExact=$statusExact; MediaExact=$mediaExact; BodyExact=$bodyExact; DecisionExpected=$decisionExpected }
            $results.Add($result)
            Write-Output (("{0}{1:000} ID={2} STATUS_EXACT={3} MEDIA_EXACT={4} BODY_EXACT={5} DECISION_EXPECTED={6}") -f $ResultMarker, ($index+1), $case.Id, $statusExact.ToString().ToLowerInvariant(), $mediaExact.ToString().ToLowerInvariant(), $bodyExact.ToString().ToLowerInvariant(), $decisionExpected.ToString().ToLowerInvariant())
        }
        Write-Output $CountMarker
        if (-not (Test-BoundaryAuthorizationDecision @($results) $configuration.Count)) {
            Write-Output 'BOUNDARY_AUTH_DIFFERENTIAL_GATE=FAIL'; exit 5
        }
        Write-Output $PassMarker
        Write-Output 'BOUNDARY_AUTH_DIFFERENTIAL_GATE=PASS'
    } finally {
        if ($client) { $client.Dispose() }
        Stop-DifferentialCandidate $candidate
    }
}
