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
        "'-CandidateDataDirectory'",
        'CandidateWfs20DataDirectory',
        'CandidateWfs20HistoryPath',
        'CandidateWfs20TileCacheDirectory',
        'CandidateWfs20StatePath',
        'ReusablePrefixDirectory',
        'ExpectedReusableSuiteCount',
        'function Import-ReusablePrefix',
        'reusable OGC CITE suites are not an exact completed prefix',
        'reused_failure_checkpoint_sha256',
        'executed_suite_count',
        "`$SuiteId -ceq 'ets-wfs20'",
        'combined and WFS 2.0 candidate data directories must be distinct',
        '[IO.Directory]::Move($consoleOutput, $SuiteOutput)',
        "'docs\ogc-cite-exact-v013-cardinality-policy.json'",
        'total = [int]$cardinalityPolicy.wms11.expected_total',
        'total = [int]$cardinalityPolicy.wms13.expected_total',
        'cardinality_policy_sha256 = $cardinalityPolicyRecord.Snapshot.Digest',
        "'ets-wfs10' = [pscustomobject]@{ total = 290; passed = 290; skipped = 0 }",
        "'ets-wfs11' = [pscustomobject]@{ total = 99; passed = 99; skipped = 0 }",
        "'ets-wfs20' = [pscustomobject]@{ total = 183; passed = 183; skipped = 0 }",
        "'ets-wmts10' = [pscustomobject]@{ total = 62; passed = 62; skipped = 0 }",
        "throw 'exact OGC candidate set requires the full-applicability profile'",
        "throw 'exact OGC candidate set requires the prebuilt release candidate profile'",
        "[string]`$manifest.candidate_execution_mode -cne 'prebuilt-release'",
        "[void]`$start.ArgumentList.Add('-PrebuiltCandidate')",
        "'-AuthenticatedForwarding'",
        "'-Wfs202ExecutionProfile'",
        'qualification_commit = $ExpectedQualificationCommit',
        'candidate_binary_sha256 -cne $ExpectedCandidateBinarySha256',
        'teamengine_common_libs_sha256',
        '-ExpectedCandidateBinarySha256 $candidateSnapshot.Digest.Substring(7)',
        '$ExpectedSourceCommit, $ExpectedQualificationCommit,',
        'requires every attempt-local runtime input',
        "'ets-wcs10' = [pscustomobject]@{ total = 80; passed = 80; skipped = 0 }",
        '-ExpectedResult $expectedSuiteResults[$suiteId]',
        'accepted a zero-error under-cardinality suite manifest',
        'OGC_CITE_CANDIDATE_SET_ZERO_PREFIX_SELF_TEST=PASS'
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
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_FAILURE_PRESERVATION_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_SELF_TEST=PASS') {
    throw 'OGC CITE candidate-set runner self-test failed'
}

Write-Output 'OGC_CITE_CANDIDATE_SET_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0
