$ErrorActionPreference = 'Stop'

$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust '.github\workflows\ci.yml'
$writerPath = Join-Path $PSScriptRoot 'write-hosted-build-component-evidence.ps1'
$signerPath = Join-Path $PSScriptRoot 'create-and-verify-component-signature.ps1'

if (-not (Test-Path -LiteralPath $writerPath -PathType Leaf)) {
    throw 'hosted-build component evidence writer is missing'
}
if (-not (Test-Path -LiteralPath $signerPath -PathType Leaf)) {
    throw 'hosted-build component direct signer is missing'
}

$workflow = Get-Content -LiteralPath $workflowPath -Raw
$requiredPatterns = @(
    '(?m)^  hosted-build-component:\r?$',
    '(?m)^    if: github\.event_name == ''workflow_dispatch''\r?$',
    '(?m)^    needs: \[test, supply-chain, network-isolated-build\]\r?$',
    '(?m)^          name: network-isolated-build-evidence\r?$',
    '(?m)^          name: rehearsed-runtime-image\r?$',
    '(?m)^          name: cyclonedx-sbom-attestations\r?$',
    '(?m)^        run: \./tools/write-hosted-build-component-evidence\.ps1 ',
    '(?m)^        run: cargo run --locked -p compat-tests --bin component-evidence-gate -- ',
    '(?m)^        run: \./tools/create-and-verify-component-signature\.ps1 .*hosted-build-report\.json\r?$',
    '(?m)^          name: hosted-build-component-evidence\r?$'
)
foreach ($pattern in $requiredPatterns) {
    if ($workflow -notmatch $pattern) {
        throw 'hosted-build component evidence workflow policy is incomplete'
    }
}

$selfTest = (& $writerPath -SelfTest 2>&1 | Out-String)
if ($selfTest -notmatch 'HOSTED_BUILD_COMPONENT_EVIDENCE_SELF_TEST=PASS') {
    throw 'hosted-build component evidence writer self-test failed'
}
if ($selfTest -notmatch 'HOSTED_BUILD_SIGSTORE_RETRY_SELF_TEST=PASS') {
    throw 'hosted-build Sigstore retry contract self-test failed'
}

$signerSelfTest = (& $signerPath -SelfTest 2>&1 | Out-String)
if ($signerSelfTest -notmatch 'HOSTED_BUILD_COMPONENT_SIGNATURE_SELF_TEST=PASS') {
    throw 'hosted-build component direct signer self-test failed'
}

Write-Output 'HOSTED_BUILD_COMPONENT_EVIDENCE_POLICY_GATE=PASS'
