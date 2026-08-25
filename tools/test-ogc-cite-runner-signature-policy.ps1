$ErrorActionPreference = 'Stop'
$verifier = Join-Path $PSScriptRoot 'verify-ogc-cite-runner-signature.ps1'
$intake = Join-Path $PSScriptRoot 'test-ogc-cite-evidence.ps1'
$matrix = Join-Path $PSScriptRoot 'test-ogc-conformance-matrix.ps1'
$assembler = Join-Path $PSScriptRoot 'write-ogc-conformance-component-evidence.ps1'
foreach ($path in @($verifier, $intake, $matrix, $assembler)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw 'OGC runner signature policy input is missing' }
}
$verifierSource = Get-Content -LiteralPath $verifier -Raw
foreach ($required in @(
        "verifier_id -cne 'cosign-v3.0.6'", 'verify-blob --bundle', '--trusted-root',
        '--certificate-identity', '--certificate-oidc-issuer',
        'OGC_CITE_RUNNER_SIGNATURE_GATE=PASS')) {
    if (-not $verifierSource.Contains($required, [StringComparison]::Ordinal)) {
        throw 'OGC runner signature verifier lost a fail-closed contract'
    }
}
if ($verifierSource -notmatch "TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY" -or
    $verifierSource -notmatch "TASTEGEO_OGC_CITE_OIDC_ISSUER" -or
    $verifierSource -notmatch "3\\.0\\.6") {
    throw 'OGC runner signature verifier is not identity and version pinned'
}
foreach ($path in @($intake, $matrix, $assembler)) {
    $source = Get-Content -LiteralPath $path -Raw
    foreach ($parameter in @(
            'RunnerVerifierBinaryPath', 'RunnerVerificationPolicyPath', 'RunnerTrustRootPath')) {
        if (-not $source.Contains($parameter, [StringComparison]::Ordinal)) {
            throw 'OGC release path does not propagate pinned runner verification inputs'
        }
    }
}
$intakeSource = Get-Content -LiteralPath $intake -Raw
if (-not $intakeSource.Contains('verify-ogc-cite-runner-signature.ps1', [StringComparison]::Ordinal) -or
    -not $intakeSource.Contains('OGC_CITE_RUNNER_SIGNATURE_VERIFIED=1', [StringComparison]::Ordinal)) {
    throw 'OGC CITE intake does not directly enforce cryptographic runner verification'
}
$selfTest = (& $verifier -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $selfTest -notmatch 'OGC_CITE_RUNNER_SIGNATURE_POLICY_SELF_TEST=PASS' -or
    $selfTest -notmatch 'OGC_CITE_RUNNER_SIGNATURE_SELF_TEST=PASS') {
    throw 'OGC runner signature verifier self-test failed'
}
Write-Output 'OGC_CITE_RUNNER_SIGNATURE_POLICY_GATE=PASS'
