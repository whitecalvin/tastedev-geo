param(
    [switch]$RequireReleaseEvidence,
    [string]$ExternalEvidenceManifest,
    [string]$ExternalEvidenceRoot,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedImageDigest,
    [string]$RunnerVerifierBinaryPath,
    [string]$RunnerVerificationPolicyPath,
    [string]$RunnerTrustRootPath
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $rust 'docs/ogc-conformance-matrix.json'
$requiredServices = @('OWS', 'WMS', 'WFS', 'WMTS', 'WCS')
$requiredExternalServices = @('WMS', 'WFS', 'WMTS', 'WCS')

if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw 'OGC conformance matrix manifest is missing'
}
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
if ($manifest.schema_version -ne 1 -or $manifest.profile -ne 'core-required' -or $manifest.release_evidence -ne $false) {
    throw 'OGC conformance matrix metadata is invalid'
}
$cases = @($manifest.cases)
if ($cases.Count -eq 0) { throw 'OGC conformance matrix is empty' }
$ids = @{}
foreach ($case in $cases) {
    if ([string]::IsNullOrWhiteSpace($case.id) -or $case.id -notmatch '^[A-Z]+-[0-9]{3}$') {
        throw 'OGC conformance matrix case id is invalid'
    }
    if ($ids.ContainsKey($case.id)) { throw "duplicate OGC conformance case: $($case.id)" }
    $ids[$case.id] = $true
    if ($case.status -notin @('automated', 'external-pending')) {
        throw "invalid OGC conformance status: $($case.id)"
    }
    if ([string]::IsNullOrWhiteSpace($case.service) -or [string]::IsNullOrWhiteSpace($case.version) -or [string]::IsNullOrWhiteSpace($case.operation)) {
        throw "incomplete OGC conformance case: $($case.id)"
    }
}
foreach ($service in $requiredServices) {
    if (-not ($cases.service -contains $service)) { throw "missing OGC service coverage: $service" }
}
foreach ($service in $requiredExternalServices) {
    $external = @($cases | Where-Object { $_.service -eq $service -and $_.status -eq 'external-pending' })
    if ($external.Count -eq 0) { throw "missing external conformance evidence boundary: $service" }
}

$componentSelfTest = (& (Join-Path $PSScriptRoot 'write-ogc-conformance-component-evidence.ps1') `
        -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $componentSelfTest -notmatch 'OGC_CONFORMANCE_COMPONENT_EVIDENCE_SELF_TEST=PASS') {
    throw 'OGC conformance component assembler self-test failed'
}
Write-Output 'OGC_COMPONENT_ASSEMBLER_SELF_TEST=PASS'

$citeSelfTest = (& (Join-Path $PSScriptRoot 'test-ogc-cite-evidence.ps1') `
        -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $citeSelfTest -notmatch 'OGC_CITE_SUITE_RELABEL_SELF_TEST=PASS' -or
    $citeSelfTest -notmatch 'OGC_CITE_EVIDENCE_SELF_TEST=PASS') {
    throw 'OGC CITE evidence intake self-test failed'
}
Write-Output 'OGC_CITE_INTAKE_SELF_TEST=PASS'

Push-Location $rust
try {
    $passed = 0
    foreach ($case in @($cases | Where-Object status -eq 'automated')) {
        if ($case.runner -ne 'cargo-test' -or [string]::IsNullOrWhiteSpace($case.crate) -or [string]::IsNullOrWhiteSpace($case.test)) {
            throw "unsupported or incomplete OGC conformance runner: $($case.id)"
        }
        $output = (& cargo test -q -p $case.crate --all-features $case.test -- --exact 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or $output -notmatch 'test result: ok\. 1 passed; 0 failed;') {
            throw "OGC case failed or executed no exact test: $($case.id)"
        }
        $passed++
        Write-Output "OGC_CASE $($case.id) PASS"
    }
} finally {
    Pop-Location
}

$externalArguments = @(
    $ExternalEvidenceManifest, $ExternalEvidenceRoot, $ExpectedSourceCommit, $ExpectedImageDigest,
    $RunnerVerifierBinaryPath, $RunnerVerificationPolicyPath, $RunnerTrustRootPath
)
$providedExternalArguments = @($externalArguments | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }).Count
if ($providedExternalArguments -ne 0 -and $providedExternalArguments -ne $externalArguments.Count) {
    throw 'external OGC evidence arguments must be supplied together'
}

$externalPassed = 0
if ($providedExternalArguments -eq $externalArguments.Count) {
    $verifier = Join-Path $PSScriptRoot 'test-ogc-cite-evidence.ps1'
    $externalOutput = (& $verifier -ManifestPath $ExternalEvidenceManifest -EvidenceRoot $ExternalEvidenceRoot `
            -ExpectedSourceCommit $ExpectedSourceCommit -ExpectedImageDigest $ExpectedImageDigest `
            -RunnerVerifierBinaryPath $RunnerVerifierBinaryPath `
            -RunnerVerificationPolicyPath $RunnerVerificationPolicyPath `
            -RunnerTrustRootPath $RunnerTrustRootPath 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $externalOutput -notmatch 'OGC_CITE_EXTERNAL_REPORT_PASS=7' -or
        $externalOutput -notmatch 'OGC_CITE_EXTERNAL_PASS=4' -or
        $externalOutput -notmatch 'OGC_CITE_EVIDENCE_GATE=PASS') {
        throw 'external OGC conformance evidence failed validation'
    }
    $externalPassed = $requiredExternalServices.Count
}

$pending = @($cases | Where-Object status -ne 'automated')
Write-Output "OGC_AUTOMATED_PASS=$passed"
Write-Output "OGC_EXTERNAL_PASS=$externalPassed"
Write-Output "OGC_EXTERNAL_PENDING=$($pending.Count - $externalPassed)"
if ($externalPassed -ne $pending.Count) {
    Write-Output 'OGC_CONFORMANCE_GATE=HOLD'
    if ($RequireReleaseEvidence) { throw 'external OGC conformance evidence is incomplete' }
} else {
    Write-Output 'OGC_CONFORMANCE_GATE=PASS'
}
