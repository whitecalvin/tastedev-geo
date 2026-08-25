param()

$ErrorActionPreference = 'Stop'
$runner = Join-Path $PSScriptRoot 'run-ogc-cite-candidate-set.ps1'
if (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
    throw 'OGC CITE candidate-set runner is missing'
}

$source = Get-Content -LiteralPath $runner -Raw
foreach ($requiredFragment in @(
        "'ogc-cite-candidate-suite-' + [guid]::NewGuid().ToString('N')",
        "'-OutputDirectory', `$consoleOutput",
        '[IO.Directory]::Move($consoleOutput, $SuiteOutput)',
        "'ets-wms11' = [pscustomobject]@{ total = 88; passed = 88; skipped = 0 }",
        "'ets-wms13' = [pscustomobject]@{ total = 222; passed = 222; skipped = 0 }",
        "'ets-wfs10' = [pscustomobject]@{ total = 290; passed = 290; skipped = 0 }",
        "'ets-wfs11' = [pscustomobject]@{ total = 99; passed = 99; skipped = 0 }",
        "'ets-wfs20' = [pscustomobject]@{ total = 812; passed = 290; skipped = 522 }",
        "'ets-wmts10' = [pscustomobject]@{ total = 62; passed = 45; skipped = 17 }",
        "'ets-wcs10' = [pscustomobject]@{ total = 80; passed = 80; skipped = 0 }",
        '-ExpectedResult $expectedSuiteResults[$suiteId]',
        '[string]$CandidateBaseUri',
        '[string]$CandidateContainerId',
        '[string]$ExpectedCandidateImageDigest',
        '[string]$ExpectedCandidateRuntimeImageDigest',
        '[string]$ExpectedRuntimeArchiveDigest',
        '[string]$ExpectedRunnerSourceCommit',
        'function Get-ExternalContainerIdentity',
        "'-CandidateBaseUri'",
        'candidate_execution_mode',
        'candidate_runtime_identity_digest',
        'candidate_runtime_image_digest',
        'runner_source_commit',
        'accepted a zero-error under-cardinality suite manifest',
        'OGC_CITE_CANDIDATE_SET_ZERO_PREFIX_SELF_TEST=PASS',
        'OGC_CITE_CANDIDATE_SET_EXTERNAL_IDENTITY_SELF_TEST=PASS'
    )) {
    if (-not $source.Contains($requiredFragment, [StringComparison]::Ordinal)) {
        throw 'OGC CITE candidate-set direct-child staging policy is incomplete'
    }
}

$result = (& $runner -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_CARDINALITY_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_MUTATION_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_MANIFEST_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_ZERO_PREFIX_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_EXTERNAL_IDENTITY_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_FAILURE_PRESERVATION_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_SELF_TEST=PASS') {
    throw 'OGC CITE candidate-set runner self-test failed'
}

Write-Output 'OGC_CITE_CANDIDATE_SET_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0
