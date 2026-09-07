param()

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$workflowRoot = Join-Path $root '.github\workflows'
$workflowFiles = @()
if (Test-Path -LiteralPath $workflowRoot -PathType Container) {
    $workflowFiles = @(Get-ChildItem -LiteralPath $workflowRoot -Recurse -File |
        Where-Object Extension -in @('.yml', '.yaml'))
}
if ($workflowFiles.Count -ne 0) {
    throw 'GitHub Actions workflow files are prohibited'
}

$policyPath = Join-Path $root '.github\README.md'
if (-not (Test-Path -LiteralPath $policyPath -PathType Leaf)) {
    throw 'GitHub Actions disabled policy is missing'
}
$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8
foreach ($required in @('GitHub Actions is intentionally disabled',
        'must contain no workflow YAML files', 'must not start a billable GitHub Actions job')) {
    if (-not $policy.Contains($required, [StringComparison]::Ordinal)) {
        throw 'GitHub Actions disabled policy is incomplete'
    }
}

Write-Output 'GITHUB_ACTIONS_WORKFLOW_COUNT=0'
Write-Output 'GITHUB_ACTIONS_DISABLED_POLICY_GATE=PASS'
