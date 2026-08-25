$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust '.github\workflows\ogc-cite-independent-signer.yml'
$workflow = Get-Content -LiteralPath $workflowPath -Raw -Encoding UTF8

$requiredPatterns = @(
    '(?ms)^on:\r?\n  workflow_dispatch:\r?\n    inputs:',
    '(?ms)^permissions:\r?\n  contents: read\r?\n  id-token: write\r?$',
    '(?m)^    environment: ogc-cite-independent-signer\r?$',
    '(?m)^    timeout-minutes: 10\r?$',
    '(?m)^          if \(\$env:GITHUB_REF -cne ''refs/heads/main''\)',
    '(?m)^        uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4\r?$',
    '(?m)^        uses: sigstore/cosign-installer@6f9f17788090df1f26f669e9d70d6ae9567deba6 # v4\.1\.2\r?$',
    '(?m)^          cosign-release: v3\.0\.6\r?$',
    '(?m)^          & cosign sign-blob --yes --bundle \$bundle \$statement \*> \$null\r?$',
    '(?m)^          & cosign verify-blob \$statement --bundle \$bundle `\r?$',
    '(?m)^        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02 # v4\r?$',
    '(?m)^          name: ogc-cite-independent-signature\r?$'
)
foreach ($pattern in $requiredPatterns) {
    if ($workflow -notmatch $pattern) { throw "Independent signer policy is missing: $pattern" }
}
foreach ($forbidden in @('push:', 'pull_request:', 'schedule:', 'contents: write', 'actions: write')) {
    if ($workflow.Contains($forbidden, [StringComparison]::Ordinal)) {
        throw "Independent signer enables a forbidden trigger or permission: $forbidden"
    }
}

$temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) `
    ("tastegeo-ogc-signer-policy-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
try {
    New-Item -ItemType Directory -Path $temporaryRoot | Out-Null
    $source = Join-Path $rust 'docs\ogc-cite-execution-statement.template.json'
    $statementPath = Join-Path $temporaryRoot 'execution-statement.json'
    $statement = Get-Content -LiteralPath $source -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
    $statement.source_commit = '1' * 40
    $statement.candidate_image_digest = 'sha256:' + ('2' * 64)
    $policyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
    $statement.suite_policy_sha256 = 'sha256:' +
        (Get-FileHash -LiteralPath $policyPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $statement.runner_environment_digest = 'sha256:' + ('3' * 64)
    $statement.runner_identity_digest = 'sha256:' + ('4' * 64)
    foreach ($report in @($statement.reports)) {
        $report.sha256 = '5' * 64
        $report.bytes = 1
    }
    $statement | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $statementPath -Encoding utf8NoBOM
    $digest = (Get-FileHash -LiteralPath $statementPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $output = (& (Join-Path $PSScriptRoot 'test-ogc-cite-signing-input.ps1') `
        -StatementPath $statementPath -ExpectedSha256 $digest -PolicyRoot $rust 2>&1 | Out-String)
    if ($output -notmatch 'OGC_CITE_SIGNING_INPUT_GATE=PASS') {
        throw "Independent signer rejected a valid statement: $($output.Trim())"
    }

    $statement.runner_identity_digest = 'sha256:' + ('0' * 64)
    $statement | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $statementPath -Encoding utf8NoBOM
    $digest = (Get-FileHash -LiteralPath $statementPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $rejected = $false
    try {
        & (Join-Path $PSScriptRoot 'test-ogc-cite-signing-input.ps1') `
            -StatementPath $statementPath -ExpectedSha256 $digest -PolicyRoot $rust *> $null
    } catch {
        $rejected = $true
    }
    if (-not $rejected) { throw 'Independent signer accepted a HOLD statement' }
} finally {
    if (Test-Path -LiteralPath $temporaryRoot) {
        [IO.Directory]::Delete($temporaryRoot, $true)
    }
}

Write-Output 'OGC_CITE_INDEPENDENT_SIGNER_POLICY_GATE=PASS'
