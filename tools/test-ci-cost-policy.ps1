param([switch]$SelfTest)

$ErrorActionPreference = 'Stop'
$guard = Join-Path $PSScriptRoot 'test-github-actions-disabled.ps1'
if (-not (Test-Path -LiteralPath $guard -PathType Leaf)) {
    throw 'GitHub Actions disabled guard is missing'
}
$output = (& $guard 2>&1 | Out-String)
if ($output -notmatch 'GITHUB_ACTIONS_WORKFLOW_COUNT=0' -or
    $output -notmatch 'GITHUB_ACTIONS_DISABLED_POLICY_GATE=PASS') {
    throw 'GitHub Actions disabled policy failed'
}

if ($SelfTest) {
    Write-Output 'CI_COST_POLICY_SELF_TEST=PASS'
}
Write-Output 'CI_COST_POLICY_GATE=PASS'
