param([switch]$SelfTest)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust '.github\workflows\ci.yml'

function Assert-Match([string]$Text, [string]$Pattern, [string]$Message) {
    if ($Text -notmatch $Pattern) {
        throw $Message
    }
}

function Test-CiCostPolicy([string]$Workflow) {
    Assert-Match $Workflow '(?ms)^on:\r?\n  push:\r?\n    branches: \[main\]\r?\n  pull_request:\r?\n    branches: \[main\]\r?\n  schedule:' `
        'automatic CI must be limited to pull requests targeting main and pushes to main'
    Assert-Match $Workflow '(?ms)^concurrency:\r?\n  group: ci-\$\{\{ github\.event_name \}\}-\$\{\{ github\.event\.pull_request\.number \|\| github\.ref \}\}\r?\n  cancel-in-progress: \$\{\{ github\.event_name == ''pull_request'' \}\}' `
        'pull-request concurrency cancellation policy is missing or weakened'

    Assert-Match $Workflow '(?ms)^  test:\r?\n    if: github\.event_name != ''schedule''\r?\n    runs-on: ubuntu-latest\r?\n    timeout-minutes: 20\r?$' `
        'fast test job must run outside the weekly schedule with a bounded timeout'
    $fastTest = [regex]::Match(
        $Workflow,
        '(?ms)^  test:\r?\n(?<job>.*?)(?=^  [a-zA-Z0-9_-]+:\r?$)'
    )
    if (-not $fastTest.Success -or
        $fastTest.Groups['job'].Value -notmatch
            '(?m)^      - name: Verify release runbook source closure\r?\n        shell: pwsh\r?\n        run: \./tools/test-release-runbook-source-closure\.ps1\r?$') {
        throw 'fast test job must enforce release runbook source closure'
    }
    Assert-Match $Workflow '(?ms)^  scheduled-security:\r?\n    if: github\.event_name == ''schedule''\r?\n    runs-on: ubuntu-latest\r?\n    timeout-minutes: 25\r?\n    permissions:\r?\n      contents: read\r?$' `
        'weekly security job must be read-only with a bounded timeout'
    $scheduledSecurity = [regex]::Match(
        $Workflow,
        '(?ms)^  scheduled-security:\r?\n(?<job>.*?)(?=^  [a-zA-Z0-9_-]+:\r?$)'
    )
    if (-not $scheduledSecurity.Success -or $scheduledSecurity.Groups['job'].Value -match 'id-token:') {
        throw 'weekly security job must not receive an OIDC token permission'
    }
    Assert-Match $Workflow '(?ms)^  supply-chain:\r?\n    if: github\.event_name == ''workflow_dispatch''\r?\n    runs-on: ubuntu-latest\r?\n    timeout-minutes: 30\r?$' `
        'SBOM/signing supply-chain job must be release-only with a bounded timeout'
    Assert-Match $Workflow '(?ms)^  network-isolated-build:\r?\n    if: github\.event_name == ''workflow_dispatch''\r?\n    runs-on: ubuntu-latest\r?\n    timeout-minutes: 30\r?$' `
        'network-isolated OCI build must be release-only'
    Assert-Match $Workflow '(?ms)^  coverage-fuzz:\r?\n    if: github\.event_name == ''schedule'' \|\| github\.event_name == ''workflow_dispatch''\r?$' `
        'hosted fuzz must be weekly-or-release-only'

    foreach ($job in 'hosted-build-component','license-review-component','distributed-runtime-node','distributed-runtime-aggregate') {
        Assert-Match $Workflow ("(?ms)^  " + [regex]::Escape($job) + ":\r?\n    if: github\.event_name == 'workflow_dispatch'\r?$") `
            "release evidence job is not manual-only: $job"
    }
}

if (-not (Test-Path -LiteralPath $workflowPath -PathType Leaf)) {
    throw 'CI workflow is missing'
}

$workflow = Get-Content -LiteralPath $workflowPath -Raw
Test-CiCostPolicy $workflow

if ($SelfTest) {
    $mutations = @(
        @('branches: [main]', 'branches: [costly-branch]'),
        @("if: github.event_name == 'workflow_dispatch'", "if: github.event_name == 'push'"),
        @('cancel-in-progress: ${{ github.event_name == ''pull_request'' }}', 'cancel-in-progress: false'),
        @("if: github.event_name == 'schedule'", "if: github.event_name != 'pull_request'"),
        @('./tools/test-release-runbook-source-closure.ps1', 'Write-Output closure-skipped')
    )
    foreach ($mutation in $mutations) {
        $mutated = $workflow.Replace($mutation[0], $mutation[1])
        if ($mutated -ceq $workflow) {
            throw 'CI cost policy self-test mutation did not apply'
        }
        $rejected = $false
        try {
            Test-CiCostPolicy $mutated
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'CI cost policy self-test accepted a weakened workflow'
        }
    }
    Write-Output 'CI_COST_POLICY_SELF_TEST=PASS'
}

Write-Output 'CI_COST_POLICY_GATE=PASS'
