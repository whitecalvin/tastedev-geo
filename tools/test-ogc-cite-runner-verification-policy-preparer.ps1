$ErrorActionPreference = 'Stop'
$preparer = Join-Path $PSScriptRoot 'prepare-ogc-cite-runner-verification-policy.ps1'
if (-not (Test-Path -LiteralPath $preparer -PathType Leaf)) {
    throw 'OGC runner verification policy preparer is missing'
}
$source = Get-Content -LiteralPath $preparer -Raw
foreach ($contract in @(
        'cosign-v3.0.6', 'verifier_binary_digest', 'trust_root_digest',
        'certificate_identity_digest', 'certificate_oidc_issuer_digest',
        'TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY', 'TASTEGEO_OGC_CITE_OIDC_ISSUER',
        '[IO.Directory]::Move($staging, $output)', 'OGC_CITE_RUNNER_POLICY_GATE=PASS')) {
    if (-not $source.Contains($contract, [StringComparison]::Ordinal)) {
        throw 'OGC runner policy preparer lost a fail-closed contract'
    }
}
$output = (& $preparer -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch 'OGC_CITE_RUNNER_POLICY_REDACTION_SELF_TEST=PASS' -or
    $output -notmatch 'OGC_CITE_RUNNER_POLICY_CREATE_NEW_SELF_TEST=PASS' -or
    $output -notmatch 'OGC_CITE_RUNNER_POLICY_SELF_TEST=PASS') {
    throw 'OGC runner policy preparer self-test failed'
}
Write-Output 'OGC_CITE_RUNNER_POLICY_PREPARER_GATE=PASS'
