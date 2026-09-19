$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$assessmentPath = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-binding-assessment.json'
$assessment = Get-Content -LiteralPath $assessmentPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 32

function Assert-BoundFile([string]$RelativePath, [string]$ExpectedDigest) {
    if ([string]::IsNullOrWhiteSpace($RelativePath) -or
        $RelativePath -match '(^|[\\/])\.\.([\\/]|$)' -or
        $ExpectedDigest -notmatch '^[0-9a-f]{64}$') {
        throw 'OGC_BINDING_INVALID_FILE_CONTRACT'
    }
    $path = Join-Path $root $RelativePath
    $item = Get-Item -LiteralPath $path -Force
    if ($item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "OGC_BINDING_INVALID_FILE=$RelativePath"
    }
    $actual = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -cne $ExpectedDigest) {
        throw "OGC_BINDING_DIGEST_MISMATCH=$RelativePath"
    }
}

if ([int]$assessment.schema_version -ne 1 -or
    [string]$assessment.product -cne 'TasteGeo' -or
    [string]$assessment.profile_id -cne 'native-windows-v1' -or
    [string]$assessment.decision -cne 'rerun-required' -or
    [bool]$assessment.release_evidence -or
    [string]$assessment.release_revision -cne '0fed47ab71a924cd43fa3e6509f0f9bcfd810401') {
    throw 'OGC_BINDING_ASSESSMENT_IDENTITY_INVALID'
}

Assert-BoundFile ([string]$assessment.exact_candidate.binary_path) `
    ([string]$assessment.exact_candidate.binary_sha256)
Assert-BoundFile ([string]$assessment.exact_candidate.cargo_lock_path) `
    ([string]$assessment.exact_candidate.cargo_lock_sha256)
Assert-BoundFile ([string]$assessment.suite_policy.path) `
    ([string]$assessment.suite_policy.sha256)
Assert-BoundFile ([string]$assessment.preparation_state.runner_path) `
    ([string]$assessment.preparation_state.runner_sha256)
Assert-BoundFile ([string]$assessment.preparation_state.runner_contract_test_path) `
    ([string]$assessment.preparation_state.runner_contract_test_sha256)
Assert-BoundFile ([string]$assessment.preparation_state.console_runner_path) `
    ([string]$assessment.preparation_state.console_runner_sha256)
Assert-BoundFile ([string]$assessment.preparation_state.execution_orchestrator_path) `
    ([string]$assessment.preparation_state.execution_orchestrator_sha256)
Assert-BoundFile ([string]$assessment.preparation_state.prebuilt_admission_path) `
    ([string]$assessment.preparation_state.prebuilt_admission_sha256)
Assert-BoundFile ([string]$assessment.preparation_state.execution_contract_test_path) `
    ([string]$assessment.preparation_state.execution_contract_test_sha256)
Assert-BoundFile ([string]$assessment.preparation_state.source_manifest_path) `
    ([string]$assessment.preparation_state.source_manifest_sha256)
if (-not (Test-Path -LiteralPath (Join-Path $root `
        ([string]$assessment.execution_state.last_attempt_evidence)) -PathType Leaf)) {
    throw 'OGC_BINDING_LAST_ATTEMPT_EVIDENCE_MISSING'
}

$expectedSuites = @('ets-wms11', 'ets-wms13', 'ets-wfs10', 'ets-wfs11',
    'ets-wfs20', 'ets-wmts10', 'ets-wcs10')
$actualSuites = @($assessment.required_execution.suites | ForEach-Object { [string]$_.id })
if ([int]$assessment.suite_policy.required_suite_count -ne 7 -or
    ($actualSuites -join ',') -cne ($expectedSuites -join ',') -or
    @($assessment.required_execution.suites | Where-Object {
            [int]$_.expected_total -ne [int]$_.expected_passed -or
            [int]$_.expected_failed -ne 0 -or [int]$_.expected_skipped -ne 0
        }).Count -ne 0) {
    throw 'OGC_BINDING_REQUIRED_SUITE_CONTRACT_INVALID'
}

$priorBinaryDigests = @()
foreach ($prior in @($assessment.prior_evidence)) {
    if ([bool]$prior.reusable_for_exact_candidate -or
        @($prior.invalidated_inputs).Count -lt 2) {
        throw "OGC_BINDING_PRIOR_EVIDENCE_NOT_FAIL_CLOSED=$($prior.id)"
    }
    $priorBinaryDigests += [string]$prior.binary_sha256
    if ($prior.manifest_path) {
        Assert-BoundFile ([string]$prior.manifest_path) ([string]$prior.manifest_sha256)
    } else {
        Assert-BoundFile ([string]$prior.result_path) ([string]$prior.result_sha256)
        Assert-BoundFile ([string]$prior.binding_path) ([string]$prior.binding_sha256)
    }
}

$exactBinary = [string]$assessment.exact_candidate.binary_sha256
if ($priorBinaryDigests -contains $exactBinary -or
    [bool]$assessment.required_execution.single_exact_candidate -ne $true -or
    [bool]$assessment.required_execution.automatic_retry -or
    [bool]$assessment.execution_state.preflight_started -or
    [int]$assessment.execution_state.preparation_attempts -ne 1 -or
    [int]$assessment.execution_state.last_attempt -ne 40 -or
    [string]$assessment.execution_state.last_attempt_status -cne 'failed-before-fixture' -or
    [bool]$assessment.execution_state.fixture_started -or
    [int]$assessment.execution_state.official_suite_invocations -ne 0 -or
    [bool]$assessment.execution_state.separate_authorization_required -ne $true -or
    [bool]$assessment.execution_state.separate_authorization_received -ne $true) {
    throw 'OGC_BINDING_RERUN_BOUNDARY_INVALID'
}

if (-not [bool]$assessment.preparation_state.candidate_binary_present -or
    [int]$assessment.preparation_state.source_repository_count -ne 8 -or
    [int]$assessment.preparation_state.suite_archive_pair_count -ne 7 -or
    [int]$assessment.preparation_state.teamengine_archive_count -ne 3 -or
    -not [bool]$assessment.preparation_state.docker_engine_ready -or
    -not [bool]$assessment.preparation_state.attempt_directory_exists -or
    [int]$assessment.preparation_state.matching_container_count -ne 0 -or
    [int]$assessment.preparation_state.matching_volume_count -ne 0) {
    throw 'OGC_BINDING_PREPARATION_STATE_INVALID'
}
if ([int]$assessment.execution_state.next_attempt -ne 41 -or
    [bool]$assessment.execution_state.next_attempt_authorized) {
    throw 'OGC_BINDING_NEXT_ATTEMPT_BOUNDARY_INVALID'
}

Write-Output 'EXACT_V013_OGC_PRIOR_EVIDENCE_COUNT=3'
Write-Output 'EXACT_V013_OGC_REQUIRED_SUITE_COUNT=7'
Write-Output 'EXACT_V013_OGC_REBINDABLE_COUNT=0'
Write-Output 'EXACT_V013_OGC_DECISION=RERUN_REQUIRED'
