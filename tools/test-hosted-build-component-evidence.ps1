$ErrorActionPreference = 'Stop'

$rust = Split-Path -Parent $PSScriptRoot
$writerPath = Join-Path $PSScriptRoot 'write-hosted-build-component-evidence.ps1'

if (-not (Test-Path -LiteralPath $writerPath -PathType Leaf)) {
    throw 'hosted-build component evidence writer is missing'
}
$guardOutput = & (Join-Path $PSScriptRoot 'test-github-actions-disabled.ps1') 2>&1 | Out-String
if ($guardOutput -notmatch 'GITHUB_ACTIONS_DISABLED_POLICY_GATE=PASS') {
    throw 'hosted-build component evidence must use a manual runner'
}

$selfTest = (& $writerPath -SelfTest 2>&1 | Out-String)
if ($selfTest -notmatch 'HOSTED_BUILD_COMPONENT_EVIDENCE_SELF_TEST=PASS') {
    throw 'hosted-build component evidence writer self-test failed'
}
if ($selfTest -notmatch 'HOSTED_BUILD_LOCAL_SIGNATURE_SELF_TEST=PASS') {
    throw 'hosted-build local signature contract self-test failed'
}

Write-Output 'HOSTED_BUILD_COMPONENT_EVIDENCE_POLICY_GATE=PASS'
