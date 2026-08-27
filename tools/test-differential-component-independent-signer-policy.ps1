$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust '.github\workflows\differential-component-independent-signer.yml'
$validatorPath = Join-Path $PSScriptRoot 'test-differential-component-signing-input.ps1'

if (-not (Test-Path -LiteralPath $workflowPath -PathType Leaf)) {
    throw 'The differential component independent signer workflow is missing'
}
if (-not (Test-Path -LiteralPath $validatorPath -PathType Leaf)) {
    throw 'The differential component signing-input validator is missing'
}
$workflow = Get-Content -LiteralPath $workflowPath -Raw -Encoding UTF8
$requiredPatterns = @(
    '(?ms)^on:\r?\n  workflow_dispatch:\r?\n    inputs:',
    '(?m)^      report_commit:\r?$',
    '(?m)^      report_sha256:\r?$',
    '(?m)^      source_revision:\r?$',
    '(?m)^      candidate_image_digest:\r?$',
    '(?m)^      approval:\r?$',
    '(?ms)^permissions:\r?\n  contents: read\r?\n  id-token: write\r?$',
    '(?m)^  group: differential-component-independent-signer-\$\{\{ inputs\.report_sha256 \}\}\r?$',
    '(?m)^  cancel-in-progress: false\r?$',
    '(?m)^    environment: differential-component-independent-signer\r?$',
    '(?m)^    timeout-minutes: 10\r?$',
    '(?m)^          if \(\$env:GITHUB_REF -cne ''refs/heads/main''\)',
    '(?m)^          if \(\$env:APPROVAL -cne ''SIGN-DIFFERENTIAL-COMPONENT''\)',
    '(?m)^        uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4\r?$',
    '(?m)^          sparse-checkout: external-evidence/differential-compatibility\r?$',
    '(?m)^          \./policy-source/tools/test-differential-component-signing-input\.ps1 `\r?$',
    '(?m)^        uses: sigstore/cosign-installer@6f9f17788090df1f26f669e9d70d6ae9567deba6 # v4\.1\.2\r?$',
    '(?m)^          cosign-release: v3\.0\.6\r?$',
    '(?m)^          & cosign sign-blob --yes --bundle \$bundle \$report \*> \$null\r?$',
    '(?m)^          & cosign verify-blob \$report --bundle \$bundle `\r?$',
    '(?m)^            component_id = ''differential-compatibility''\r?$',
    '(?m)^            verifier_id = ''sigstore-cosign-v3''\r?$',
    '(?m)^        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02 # v4\r?$',
    '(?m)^          name: differential-component-independent-signature\r?$'
)
foreach ($pattern in $requiredPatterns) {
    if ($workflow -notmatch $pattern) {
        throw "Differential component signer policy is missing: $pattern"
    }
}
foreach ($forbidden in @(
        'push:', 'pull_request:', 'schedule:', 'contents: write', 'actions: write',
        'cancel-in-progress: true', 'persist-credentials: true'
    )) {
    if ($workflow.Contains($forbidden, [StringComparison]::Ordinal)) {
        throw "Differential component signer enables a forbidden trigger or permission: $forbidden"
    }
}
if (@([regex]::Matches($workflow,
            '(?m)^        uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4\r?$')).Count -ne 2) {
    throw 'The differential component signer checkout cardinality is invalid'
}
$attributes = Get-Content -LiteralPath (Join-Path $rust '.gitattributes') -Raw -Encoding UTF8
foreach ($requiredAttribute in @(
        'docs/release-component-policy.json text eol=lf',
        'external-evidence/differential-compatibility/** text eol=lf'
    )) {
    if ($attributes -notmatch ('(?m)^' + [regex]::Escape($requiredAttribute) + '\r?$')) {
        throw 'The differential signer input does not have a stable LF checkout policy'
    }
}

function Write-CanonicalJson {
    param([Parameter(Mandatory)] $Value, [Parameter(Mandatory)] [string]$Path)
    $json = ($Value | ConvertTo-Json -Depth 32) -replace "`r", ''
    [IO.File]::WriteAllText($Path, $json + "`n", [Text.UTF8Encoding]::new($false))
}

function Invoke-Rejected {
    param(
        [Parameter(Mandatory)] [string]$Directory,
        [Parameter(Mandatory)] [string]$ReportDigest,
        [Parameter(Mandatory)] [string]$SourceRevision,
        [Parameter(Mandatory)] [string]$ImageDigest
    )
    $rejected = $false
    try {
        & $validatorPath -ComponentDirectory $Directory -ExpectedReportSha256 $ReportDigest `
            -ExpectedSourceRevision $SourceRevision `
            -ExpectedCandidateImageDigest $ImageDigest -PolicyRoot $rust *> $null
    } catch {
        $rejected = $true
    }
    return $rejected
}

$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd(
    [IO.Path]::DirectorySeparatorChar,
    [IO.Path]::AltDirectorySeparatorChar)
$temporaryRoot = Join-Path $temporaryBase `
    ("tastegeo-differential-component-signer-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
$safePattern = '^' + [regex]::Escape(
    $temporaryBase + [IO.Path]::DirectorySeparatorChar +
    "tastegeo-differential-component-signer-$PID-") + '[0-9a-f]{32}$'
if ($temporaryRoot -notmatch $safePattern) { throw 'The signer self-test path is invalid' }

try {
    $component = Join-Path $temporaryRoot 'component'
    $artifacts = Join-Path $component 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $source = '1' * 40
    $image = 'sha256:' + ('2' * 64)
    $checks = @(
        'same-identity', 'postgis-results', 'cancellation-timeout', 'core-services',
        'known-differences'
    )
    $inputChecks = @()
    $reportChecks = @()
    for ($index = 0; $index -lt $checks.Count; $index++) {
        $id = $checks[$index]
        $artifactPath = Join-Path $artifacts "$id.json"
        Write-CanonicalJson ([ordered]@{
                schema_version = 1
                check_id = $id
                decision = 'pass'
                source_revision = $source
                candidate_image_digest = $image
                observation_digest = 'sha256:' + (($index + 3).ToString() * 64)
            }) $artifactPath
        $digest = 'sha256:' +
            (Get-FileHash -LiteralPath $artifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $inputChecks += [ordered]@{
            id = $id
            decision = 'pass'
            evidence_digest = $digest
            relative_path = "$id.json"
        }
        $reportChecks += [ordered]@{ id = $id; evidence_digest = $digest }
    }
    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            component_id = 'differential-compatibility'
            source_revision = $source
            candidate_image_digest = $image
            checks = $inputChecks
        }) (Join-Path $component 'differential-compatibility-input.json')
    $policyPath = Join-Path $rust 'docs\release-component-policy.json'
    $policyDigest = 'sha256:' +
        (Get-FileHash -LiteralPath $policyPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $reportPath = Join-Path $component 'differential-compatibility-report.json'
    $validReport = [ordered]@{
        schema_version = 1
        component_id = 'differential-compatibility'
        decision = 'pass'
        source_revision = $source
        candidate_image_digest = $image
        policy_revision = 'core-release-components-v1'
        policy_digest = $policyDigest
        check_count = $checks.Count
        checks = $reportChecks
    }
    Write-CanonicalJson $validReport $reportPath
    $reportDigest = (Get-FileHash -LiteralPath $reportPath -Algorithm SHA256).Hash.ToLowerInvariant()

    $output = (& $validatorPath -ComponentDirectory $component `
            -ExpectedReportSha256 $reportDigest -ExpectedSourceRevision $source `
            -ExpectedCandidateImageDigest $image -PolicyRoot $rust 2>&1 | Out-String)
    if ($output -notmatch 'DIFFERENTIAL_COMPONENT_SIGNING_INPUT_FILE_COUNT=7' -or
        $output -notmatch 'DIFFERENTIAL_COMPONENT_SIGNING_INPUT_CHECK_COUNT=5' -or
        $output -notmatch 'DIFFERENTIAL_COMPONENT_SIGNING_INPUT_GATE=PASS') {
        throw "The differential component signer rejected valid input: $($output.Trim())"
    }
    if (-not (Invoke-Rejected $component ('0' * 64) $source $image)) {
        throw 'The differential component signer accepted an unapproved report digest'
    }

    $validReport.decision = 'hold'
    Write-CanonicalJson $validReport $reportPath
    $heldDigest = (Get-FileHash -LiteralPath $reportPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if (-not (Invoke-Rejected $component $heldDigest $source $image)) {
        throw 'The differential component signer accepted a held report'
    }
    $validReport.decision = 'pass'
    Write-CanonicalJson $validReport $reportPath
    $reportDigest = (Get-FileHash -LiteralPath $reportPath -Algorithm SHA256).Hash.ToLowerInvariant()

    $missingArtifact = Join-Path $artifacts 'known-differences.json'
    $savedArtifact = [IO.File]::ReadAllBytes($missingArtifact)
    [IO.File]::Delete($missingArtifact)
    if (-not (Invoke-Rejected $component $reportDigest $source $image)) {
        throw 'The differential component signer accepted a missing artifact'
    }
    [IO.File]::WriteAllBytes($missingArtifact, $savedArtifact)
    [Array]::Clear($savedArtifact, 0, $savedArtifact.Length)

    $rawReport = [IO.File]::ReadAllText($reportPath, [Text.Encoding]::UTF8)
    $duplicateReport = $rawReport.Replace(
        '  "decision": "pass",',
        "  `"decision`": `"pass`",`n  `"decision`": `"pass`","
    )
    [IO.File]::WriteAllText($reportPath, $duplicateReport, [Text.UTF8Encoding]::new($false))
    $duplicateDigest = (Get-FileHash -LiteralPath $reportPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if (-not (Invoke-Rejected $component $duplicateDigest $source $image)) {
        throw 'The differential component signer accepted duplicate JSON properties'
    }
} finally {
    if ($temporaryRoot -match $safePattern -and [IO.Directory]::Exists($temporaryRoot)) {
        [IO.Directory]::Delete($temporaryRoot, $true)
    }
}

Write-Output 'DIFFERENTIAL_COMPONENT_INDEPENDENT_SIGNER_POLICY_GATE=PASS'
