$ErrorActionPreference = 'Stop'

$packagePolicy = & (Join-Path $PSScriptRoot 'test-windows-native-package-policy.ps1') `
    2>&1 | Out-String
if ($packagePolicy -notmatch 'WINDOWS_NATIVE_PACKAGE_POLICY=PASS') {
    throw 'manual native package provenance policy failed'
}
$tracePolicy = & (Join-Path $PSScriptRoot 'test-hosted-build-trace-policy.ps1') `
    2>&1 | Out-String
if ($tracePolicy -notmatch 'HOSTED_BUILD_TRACE_POLICY_GATE=PASS') {
    throw 'manual hosted build trace provenance policy failed'
}
$guardOutput = & (Join-Path $PSScriptRoot 'test-github-actions-disabled.ps1') `
    2>&1 | Out-String
if ($guardOutput -notmatch 'GITHUB_ACTIONS_DISABLED_POLICY_GATE=PASS') {
    throw 'binary provenance must not depend on GitHub Actions'
}

Write-Output 'BINARY_PROVENANCE_POLICY_GATE=PASS'
