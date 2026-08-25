param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$runner = Join-Path $PSScriptRoot 'run-ogc-cite-oci-candidate-set.ps1'
if (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
    throw 'OGC CITE OCI candidate-set runner is missing'
}

$source = Get-Content -LiteralPath $runner -Raw -Encoding UTF8
foreach ($required in @(
        '[switch]$Apply',
        '[string]$ExpectedRunnerSourceCommit',
        'test-hosted-runtime-artifact.ps1',
        'run-ogc-cite-candidate-set.ps1',
        "'--read-only'", "'--init'", "'--cap-drop'", "'ALL'",
        "'--security-opt'", "'no-new-privileges'", "'--restart'", "'no'",
        "'--tmpfs'", "'/tmp:rw,nosuid,nodev,size=64m'",
        "'GEOSERVER_RS_ALLOW_ANONYMOUS_READ=true'",
        '-CandidateBaseUri', '-CandidateContainerId',
        '-ExpectedCandidateImageDigest', '-ExpectedCandidateRuntimeImageDigest',
        '-ExpectedRuntimeArchiveDigest',
        '-ExpectedRunnerSourceCommit',
        'Get-ArchiveRuntimeImageIdentity',
        'runtime archive OCI manifest does not bind the expected image config',
        'candidate_runtime_image_digest',
        'runner_source_commit',
        'docker container rm --force',
        'release_eligible',
        'OGC_CITE_OCI_CANDIDATE_SET_SELF_TEST=PASS'
    )) {
    if (-not $source.Contains($required, [StringComparison]::Ordinal)) {
        throw "OGC CITE OCI runner invariant is missing: $required"
    }
}
if ($source -match 'Invoke-Expression|Start-Process|cmd\.exe|--privileged|--network\s+host') {
    throw 'OGC CITE OCI runner uses an unapproved execution path'
}

$result = (& $runner -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $result -notmatch 'OGC_CITE_OCI_POSTGIS_REWRITE_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_OCI_RUNTIME_DESCRIPTOR_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_OCI_CANDIDATE_SET_SELF_TEST=PASS') {
    throw 'OGC CITE OCI candidate-set runner self-test failed'
}

Write-Output 'OGC_CITE_OCI_CANDIDATE_SET_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0
