param()

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust `
    '.github\workflows\native-differential-component-independent-signer.yml'
if (-not (Test-Path -LiteralPath $workflowPath -PathType Leaf)) {
    throw 'native differential component independent signer workflow is missing'
}
$workflow = Get-Content -LiteralPath $workflowPath -Raw -Encoding UTF8
$requiredPatterns = @(
    '(?ms)^on:\r?\n  workflow_dispatch:\r?\n    inputs:',
    '(?m)^      report_commit:\r?$',
    '(?m)^      report_sha256:\r?$',
    '(?m)^      source_revision:\r?$',
    '(?m)^      candidate_binary_digest:\r?$',
    '(?m)^      approval:\r?$',
    '(?ms)^permissions:\r?\n  contents: read\r?\n  id-token: write\r?$',
    '(?m)^  group: native-differential-component-independent-signer-\$\{\{ inputs\.report_sha256 \}\}\r?$',
    '(?m)^  cancel-in-progress: false\r?$',
    '(?m)^    environment: native-differential-component-independent-signer\r?$',
    '(?m)^    timeout-minutes: 10\r?$',
    '(?m)^          if \(\$env:GITHUB_REF -cne ''refs/heads/main''\)',
    '(?m)^          if \(\$env:APPROVAL -cne ''SIGN-NATIVE-DIFFERENTIAL-COMPONENT''\)',
    '(?m)^            -ExpectedCandidateBinaryDigest \$env:EXPECTED_CANDIDATE_BINARY_DIGEST `\r?$',
    '(?m)^        uses: sigstore/cosign-installer@6f9f17788090df1f26f669e9d70d6ae9567deba6 # v4\.1\.2\r?$',
    '(?m)^          cosign-release: v3\.0\.6\r?$',
    '(?m)^          & cosign sign-blob --yes --bundle \$bundle \$report \*> \$null\r?$',
    '(?m)^          & cosign verify-blob \$report --bundle \$bundle `\r?$',
    '(?m)^          name: native-differential-component-independent-signature\r?$'
)
foreach ($pattern in $requiredPatterns) {
    if ($workflow -notmatch $pattern) {
        throw "native differential signer policy is missing: $pattern"
    }
}
foreach ($forbidden in @(
        'push:', 'pull_request:', 'schedule:', 'contents: write', 'actions: write',
        'cancel-in-progress: true', 'persist-credentials: true',
        'candidate_image_digest:'
    )) {
    if ($workflow.Contains($forbidden, [StringComparison]::Ordinal)) {
        throw "native differential signer enables a forbidden trigger or identity: $forbidden"
    }
}
if (@([regex]::Matches($workflow,
            '(?m)^        uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4\r?$')).Count -ne 2) {
    throw 'native differential signer checkout cardinality is invalid'
}
Write-Output 'NATIVE_DIFFERENTIAL_COMPONENT_INDEPENDENT_SIGNER_POLICY_GATE=PASS'
